// SPDX-License-Identifier: MIT
/*
 * A small ring buffer driver, in the style of kernel code.
 */

#include <linux/module.h>
#include <linux/slab.h>
#include "ring.h"

#define RING_SIZE	256
#define RING_MASK	(RING_SIZE - 1)

struct ring {
	spinlock_t		lock;
	unsigned int		head;
	unsigned int		tail;
	u8			data[RING_SIZE];
	struct list_head	node;
};

static LIST_HEAD(rings);
static DEFINE_SPINLOCK(rings_lock);

static inline unsigned int ring_used(const struct ring *r)
{
	return (r->head - r->tail) & RING_MASK;
}

static int ring_push(struct ring *r, const u8 *buf, size_t len)
{
	unsigned long flags;
	size_t i;

	if (unlikely(!r || !buf))
		return -EINVAL;

	spin_lock_irqsave(&r->lock, flags);
	for (i = 0; i < len; i++) {
		if (ring_used(r) == RING_MASK)
			break;
		r->data[r->head++ & RING_MASK] = buf[i];
	}
	spin_unlock_irqrestore(&r->lock, flags);
	return i;
}

static struct ring *ring_create(gfp_t gfp)
{
	struct ring *r = kzalloc(sizeof(*r), gfp);

	if (!r)
		return ERR_PTR(-ENOMEM);
	spin_lock_init(&r->lock);
	spin_lock(&rings_lock);
	list_add_tail(&r->node, &rings);
	spin_unlock(&rings_lock);
	return r;
}

static void __exit ring_exit(void)
{
	struct ring *r, *tmp;

	list_for_each_entry_safe(r, tmp, &rings, node) {
		list_del(&r->node);
		kfree(r);
	}
}

#ifdef CONFIG_RING_DEBUG
static void ring_dump(const struct ring *r)
{
	pr_debug("ring %p: head %u tail %u\n", r, r->head, r->tail);
}
#else
static inline void ring_dump(const struct ring *r) { }
#endif

module_exit(ring_exit);
MODULE_LICENSE("Dual MIT/GPL");
