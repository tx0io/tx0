mod common;

use common::example;

#[test]
fn unguarded_field() {
    example(
        "unguarded-field",
        r#"
package cache

import "sync"

type Cache struct {
	mu    sync.Mutex
	items map[string][]byte
	hits  int
	name  string
}

func (c *Cache) Put(k string, v []byte) {
	c.mu.Lock()
	c.items[k] = v
	c.hits++
	c.mu.Unlock()
}

func (c *Cache) Len() int {
	return len(c.items) // want "`items` is read here without the mutex, but `Put` writes it while holding it"
}

func (c *Cache) Get(k string) []byte {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.hits++
	return c.getLocked(k)
}

func (c *Cache) getLocked(k string) []byte {
	return c.items[k]
}

func (c *Cache) Name() string {
	return c.name
}

func (c *Cache) Reset() {
	c.hits = 0 // want "`hits` is written here without the mutex"
}

func (c *Cache) Expire(tick <-chan int, done <-chan struct{}) {
	for {
		select {
		case <-tick:
			c.mu.Lock()
			c.hits = 0
			c.mu.Unlock()
		case <-done:
			return
		}
	}
}

func (c *Cache) Kind(k int) {
	switch k {
	case 1:
		c.mu.Lock()
		c.items = nil
		c.mu.Unlock()
	}
}

func (c *Cache) setName(n string) {
	c.name = n
}

func (c *Cache) Init() {
	c.items = map[string][]byte{}
}

func (c *Cache) Async() {
	go func() {
		_ = c.hits
	}()
}
"#,
    );
}
