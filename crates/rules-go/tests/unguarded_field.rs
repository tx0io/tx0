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

func (c *Cache) Clear() {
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

#[test]
fn unguarded_field_after_a_locking_call() {
    example(
        "unguarded-field",
        r#"package p

import "sync"

type Client struct {
	mu      sync.Mutex
	version int
	address string
}

func (c *Client) Start() error {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.version = 2
	c.address = "localhost"
	return nil
}

func (c *Client) Version() int {
	if err := c.Start(); err != nil {
		return 0
	}
	return c.version
}

func (c *Client) Address() string {
	return c.address // want "`address` is read here without the mutex, but `Start` writes it while holding it"
}
"#,
    );
}
