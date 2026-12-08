/**
 * @Project: Axolotl
 * @Creators: Claudia Varnas, Eduardo Murillo
 *
 * @details 
 * This is the file that attaches the eBPF programs to their specified attachment points that are 
 * specified in the eBPF programs. This also does the building for all components of the transactions 
 * between producers and consumer roles that the user space and kernel space hold.
 */


/*  use std::library::function */
use std::mem::MaybeUninit;                  //allows for safe memory allocation without initialization
use std::time::Duration;                    //Imports time types (seconds, etc)
use std::os::unix::io::AsFd as  _; 
use clap::{ArgAction, Parser, Subcommand};  //Command line handling
use nix::net::if_::if_nametoindex;          // wol1 conversion to system index

/* libbpf_rs libraries */
use libbpf_rs::{skel::{OpenSkel, Skel, SkelBuilder}};
use libbpf_rs::TcHookBuilder;
use libbpf_rs::TC_INGRESS;

/* import the eBPF program */
mod filtering{include!(concat!(env!("OUT_DIR"), "/filtering.skel.rs"));}

/* other rust files */
mod event;
mod userbuf;
mod lib;

use filtering::*;

/**==========================================================================================*
 * 								  Command Line Parser Setup	   	    					     *
 *===========================================================================================*/

#[derive(Parser)]
struct Cli{
    #[command(subcommand)]
    cmd: TopLevelCommand,
}

#[derive(Subcommand)]
enum TopLevelCommand{
    Ipfilter{
        #[command(subcommand)]
        cmd: IpFilterCommand
    },
    /* TODO: More programs would go below here, once we add them. */
    
}

/**
 * NOTE: This version of ipfilter takes one optional ip if passed with add command.
 * Using a String type, it can likely not take more than one ip at a time as of right now.
 */ 
#[derive(Subcommand)]
enum IpFilterCommand{
    Add{
        ip: String
    },
    Del{
        ip: String
    },
}

/**==========================================================================================*
 * 									    Axolotl Code	   								     *
 *===========================================================================================*/


/**
 * @brief run filter on the tc layer
 * 
 * @param ip from CLI
 * @return success or error
 * 
 * @details
 * This attaches the ebpf program to its hook point. 
 * It then constructs all ringbuffers and sends the information
 * to the kernel space. Following that, it begins polling the event
 * ringbuffer so that we can recieve dropped packets.
 */
fn run_filer(cmd: IpFilterCommand) -> Result<(), libbpf_rs::Error>{
    
    let mut parsed_ip: Option<u32> = None;
    let mut filter_action = 0;

    match cmd {
        IpFilterCommand::Add {ip} => {
            parsed_ip = Some(lib::parseip(&ip)?);
            filter_action = userbuf::BLOCK_IP;
        }
        IpFilterCommand::Del {ip} => {
            parsed_ip = Some(lib::parseip(&ip)?);
            filter_action = userbuf::UNBLOCK_IP;
        }
    }

     /************** Initialize BPF Skeleton **************/
    //                      (eBPFname)SkelBuilder
    let skeleton_builder = FilteringSkelBuilder::default();
    let mut open_object = MaybeUninit::uninit();
    let open_skeleton = skeleton_builder.open(&mut open_object).unwrap(); 
    let mut skeleton = open_skeleton.load().unwrap();
    
    /* assigns attach to something so its not destructed after it executes..was causing a silent crash */
    let mut __link_state = skeleton.attach();

    /************** builds the hook for the traffic control layer **************/
    let mut tc_builder = TcHookBuilder::new(skeleton.progs.tc_ingress.as_fd());
    tc_builder.ifindex(if_nametoindex("wlo1").unwrap() as i32).handle(1).priority(1); //configurations for hook

    /**
     * assigns which direction to attach to
     * 
     * INGRESS = Incoming
     * EGRESS = Outgoing
     */
    let mut ingress = tc_builder.hook(TC_INGRESS); // assigns which direction to attach to
    ingress.create()?; //creates new interface for the hook
    ingress.attach()?; // attaches the hook

    /************** creates new user ring buffer **************/
    let mut user_ring = libbpf_rs::UserRingBuffer::new(&skeleton.maps.user_ring).unwrap();

    // we only want to pass args to userbuf if the user has made some change to the filtering
    if let Some(ip) = parsed_ip{
        userbuf::pass_arguments(&mut user_ring, ip);
    }

    //Set up ring buffer with event handler
    let mut builder = libbpf_rs::RingBufferBuilder::new();
    //pulls the EventHandler function from event to create the callback
    let event_hander = event::EventHandler::new(); // creates the event handler

    builder.add(&skeleton.maps.events, move |data|{
                event_hander.handle(data);
                0
                }).unwrap(); //passes the handler into the ringbuffer as the callback

    let ringbuf = builder.build().unwrap(); // builds the buffer

    while ringbuf.poll(Duration::MAX).is_ok(){}; //continuously polls ring buffer

    ingress.detach()?;
    Ok(()) 
}

fn main() -> Result<(), libbpf_rs::Error>{

    /* Parsing command-line arguments */
    let args = Cli::parse();

    /* Matching with the type of command passed through CLI */
    match args.cmd {
        TopLevelCommand::Ipfilter {cmd} => {
            run_filter(cmd)?;
        }
    }
    Ok(())
}
