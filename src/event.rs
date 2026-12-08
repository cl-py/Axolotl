/**
 * @file event.rs
 * 
 * @brief KernelSpace -> Userspace Ringbuffer
 * 
 * @details
 * This file is responsible for the Eventhandling
 * of dropped packets. This is how we can view what
 * packets get dropped and more information on them.
 */

use blazesym::symbolize; //takes raw memory addresses and converts them to names
use nix::sys::sysinfo; // Rust bindings to Unix system Calls
use std::mem; // for reading memory from the ringbuffer
use std::time::{SystemTime, UNIX_EPOCH}; // time stamps
use std::str;

#[repr(C)]
pub struct PacketEvent{
    pub timestamp: u64,
    pub src_ip: u32,
    pub dest_ip: u32,
    pub protocol: u8,
    pub padding: [u8, 7],
}

pub struct EventHandler{

}

impl EventHandler{
    /**
     * 
     */
    
    //returns itself
    pub fn new() -> Self{
        Self{}
    }

    /**
     * @brief Callback function for kernel ringbuffer
     * 
     * @param data from kernel space
     * @return void
     * 
     * @details
     * This parses the packet data sent from kernel space. It then prints
     * the data for supervisors to view.
     */
    pub fn handle(&self, data: &[u8]){

        println!("Data: {:?}", data);

        /** this is checking that the recieved data is the same as the packetevent struct should be */
        if data.len() != mem::size_of::<PacketEvent>() {
            eprintln!(
                "Invalid size {} != {}",
                data.len(),
                mem::size_of::<PacketEvent>()
            );
            return;
        }

        /**
         * The kernel stored these in network byte order, so the in-memory
         * bytes are already a.b.c.d. to_ne_bytes() recovers them in that order.
         */
        let src = Ipv4Addr::from(event.src_ip.to_ne_bytes());
        let dst = Ipv4Addr::from(event.dest_ip.to_ne_bytes());

        let mut protocol = "";

        match(event.protocol){
            1 => "ICMP",
            6 => "TCP",
            17=> "UDP",
            _ => "OTHER",
        }

        println!(
            "[{:.3}s] dropped {} -> {} ({})",
            event.timestamp as f64 / 1e9,
            src,
            dst,
            protocol,
        );
    }
}