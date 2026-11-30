static LIST_HEAD(pending);
static DEFINE_MUTEX(lock);
static DEFINE_PER_CPU(struct counter *, counters[NR_SLOTS]);
DECLARE_BITMAP(seen, 64);

struct device_state {
	spinlock_t lock;
	unsigned long flags __aligned(8);
	void __rcu *private;
	DECLARE_BITMAP(bits, 128);
	struct list_head list;
} __packed;

static int __init setup_device(char *str)
{
	return 1;
}
__setup("device=", setup_device);

static inline int __must_check claim(struct device_state *state)
	__acquires(&state->lock)
{
	struct entry *pos;

	list_for_each_entry(pos, &state->list, node) {
		if (pos->busy)
			continue;
	}
	for_each_possible_cpu(cpu)
		count++;
	WARN_ON(!state);
	return 0;
}

static void notrace __cold report(const char __user *buf, size_t len)
{
	pr_info(DRIVER_NAME ": %zu bytes\n", len);
	printk(KERN_ERR "failed at %s\n", __func__);
}

SYSCALL_DEFINE2(example, unsigned int, fd, char __user *, buf)
{
	return container_of(buf, struct device_state, list) != NULL;
}

asmlinkage long sys_other(void);
EXPORT_SYMBOL_GPL(setup_device);
module_init(setup_device);
MODULE_LICENSE("GPL");

/* A macro for `static` in an array parameter. */
void curve25519(u8 out[at_least CURVE25519_KEY_SIZE], const u8 in[static at_least 32]);
