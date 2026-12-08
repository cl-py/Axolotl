#ifndef __DEFS_H
#define __DEFS_H

#include <linux/types.h>

enum config_action {
    BLOCK_IP   = 1,
    UNBLOCK_IP = 2,
};

/* userspace -> kernel */
struct configs {
    __u32 ip;        /* IPv4, network byte order */
    __u32 action;    /* enum config_action */
};

/* kernel -> userspace */
struct PacketEvent {
    __u64 timestamp;   /* bpf_ktime_get_ns() */
    __u32 src_ip;      /* network byte order */
    __u32 dest_ip;     /* network byte order */
    __u8  protocol;    /* IPPROTO_* number */
    __u8  pad[7];      /* explicit tail padding, zeroed */
};

#endif //__DEFS_H