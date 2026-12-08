/**
 * @file filtering.bpf.c
 * 
 * @brief bpf prog for filtering based off ip
 * 
 * @details
 * This file is the eBPF program that handles the filtering logic for Axolotl. 
 * It filters based on IP addresses passed through by the userspace program, 
 * and sends any blocked packets to userspace for reporting.
 */

#include <linux/bpf.h>
#include <linux/types.h>
#include <linux/if_ether.h>
#include <linux/ip.h>
#include <linux/pkt_cls.h>
#include <bpf/bpf_helpers.h>
#include <bpf/bpf_endian.h>

#include "defs.h"


char LICENSE[] SEC("license") = "GPL";

/**==========================================================================================*
 * 										 	 BPF Data	   								     *
 *===========================================================================================*/

struct{											//	User ring takes data from user space.
    __uint(type, BPF_MAP_TYPE_USER_RINGBUF);	//	This is used to read the configurations
    __uint(max_entries, 256 * 1024);			//  set by the client.
} user_ring SEC(".maps");						//

struct {										// Ringbuffer that takes data to the userspace
	__uint(type, BPF_MAP_TYPE_RINGBUF);			// from the kernel space. This is used when
	__uint(max_entries, 256 * 1024);			// packets are dropped and sent to the userspace
} events SEC(".maps");							// for analysis.

struct {
	__uint(type, BPF_MAP_TYPE_HASH);			// Map that stores all the current blocked IP 
	__uint(max_entries, 10 * 10240);			// addresses. Access through IP as key and will 
	__type(key, __u32);							// return if IP is blocked
	__type(value, __u8);
} blocklist SEC(".maps");

/**==========================================================================================*
 * 										 	 Code	   									     *
 *===========================================================================================*/

/**
 * @brief Save blocked packet data to ringbuffer
 * 
 * @param ip header
 * @return void
 * 
 * @details 
 * This function constructs the PacketEvent struct to send to
 * the userspace for analysis.
 */
static void report_drop(const struct iphdr *iph){
	struct PacketEvent *event;

	event = bpf_ringbuf_reserve(&events, sizeof(*evt), 0);
	if(!event)
		return;

	__builtin_memset(evt, 0, sizeof(*evt));

	event->timestamp = bpf_ktime_get_ns();
	event->src_ip = iph->saddr;
	event->dest_ip = iph->daddr;
	event->protocol = iph->protocol;

	bpf_ringbuf_submit(event, 0);
}

/**
 * @brief User ring callback function when draining
 * 
 * @param dynptr
 * @param context
 * @return 0 on success, 1 otherwise
 * 
 * @details This function allows us to read data from userspace program. Used specifically for the ip configurations.
 * 
 */
static long user_ringbuf_callback(struct bpf_dynptr *dynptr, void *context)
{
    const struct configs *data;

    data = bpf_dynptr_data(dynptr, 0, sizeof(*data));
    if (!data)
        return 1;

	switch(data->action){
		case BLOCK_IP:{
			__u8 block = 1;
			__u32 ip = data->ip;
			bpf_map_update_elem(&blocklist, &ip, &block, BPF_ANY);

			/* Print the IP that was received. Seen in trace_pipe */
			bpf_printk("blocking %pI4", &ip);
		}
		case UNBLOCK_IP:{
			__u32 ip = data->ip;
			bpf_map_delete_elem(&blocklist, &ip);

			/* Print the IP that was received. Seen in trace_pipe */
			bpf_printk("unblocking %pI4", &ip);
		}
		default:
			break;
	}

    return 0;
}

/**
 * @brief Hook for the traffic control later
 * 
 * @param ctx -> socket buffer data
 * @return Whether or not to allow the packet to proceed
 * 
 * @details	This is the hook for the traffic control layer. This is the earliest we hook into the network stack
 * 			allowing us to filter our IPs without the overhead of the rest of the stack. 
 */
SEC("tc")
int tc_ingress(struct __sk_buff *ctx)
{
	void *data = (void*)(long)ctx->data;
	void *data_end = (void*)(long)ctx->data_end;

	struct ethhdr *eth;
	struct iphdr *iph;

	/** Apply any pending config updates so they take effect immediately */
	bpf_user_ringbuf_drain(&user_ring, user_ringbuf_callback, NULL, 0);

	if (ctx->protocol == bpf_htons(ETH_P_IP)){

		eth = data;

		/**
		 * Checks if packet is too short to be Ethernet 
		 * If too short, then let it pass
		 */
		if ((void*)(eth + 1) > data_end)
			return TC_ACT_OK;

		iph = (struct iphdr*)(eth + 1);

		/** 
		 * Checks if there is a full IP header
		 * If not then we let the packet pass  
		 */
		if ((void*)(iph + 1) > data_end)
			return TC_ACT_OK;

		__u32 saddr = iph->saddr;

		// can be viewed at /sys/kernel/tracing/trace_pipe
		bpf_printk("got IPv4 packet from: %pI4, incoming to %pI4\n", &saddr, &iph->daddr);

		/**
		 * This lookups the address in the blocklist
		 * If the value is true, then we will block the
		 * address. If it is false then we will continue
		 */
		if(bpf_map_lookup_elem(&blocklist, &saddr)){
			report_drop(iph);
			return TC_ACT_SHOT;
		}

	}else if (ctx->protocol == bpf_htons(ETH_P_IPV6)){

		// IPv6 Packet
		return TC_ACT_OK;
	}else{

		/* Allow All other traffic */
		return TC_ACT_OK;
	}


	return TC_ACT_OK;
}
