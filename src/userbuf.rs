/**
 * @file userbuf.rs
 * 
 * @brief Userspace -> Kernelspace Ringbuffer
 * 
 * @details This function is responsible for holding functions that userspace may
 *          reference throughout its execution.
 */

use libbpf_rs::{UserRingBuffer};
use plain::Plain;

#[repr(C)]
pub struct configs{
    pub ip: u32,
    pub action: u32,
}

pub const BLOCK_IP: u32   = 1;
pub const UNBLOCK_IP: u32 = 2;
unsafe impl Plain for configs{}

/**==========================================================================================*
 * 									    Axolotl Code	   								     *
 *===========================================================================================*/

/**
 * @brief Send the arguments to Kernel Space
 * 
 * @param UserRingBuffer
 * @param ip
 * @param action
 * @return  void
 * 
 * @details
 * This reserves space in the ringbuffer and submits the data
 * for the kernel space (ebpf) can read the incoming ip configurations
 * 
 */
pub fn pass_arguments(user_ring: &mut UserRingBuffer, ip:u32, action:u32) {
    /** reserve in bytes how much space */
    let mut buffersample = user_ring.reserve(std::mem::size_of::<configs>()); 

    /** conversion of the UserRingBufferSample into configs struct */
    let bytes = buffersample.as_mut();
    let my_struct = plain::from_mut_bytes::<configs>(bytes).unwrap();

    /** Manually setting values */
    my_struct.ip = ip;
    my_struct.action = action;

    /** Submit and forget */
    let _ = user_ring.submit(buffersample);
}
