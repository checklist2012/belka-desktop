package main

import (
	"context"
	"fmt"
	"net/url"
	"sync"
	"testing"
	"time"

	"github.com/yggdrasil-network/yggdrasil-go/src/core"
)

type fakePeerCore struct {
	mu    sync.Mutex
	links map[string]bool
	max   int
	adds  []string
}

func (c *fakePeerCore) AddPeer(u *url.URL, _ string) error {
	c.mu.Lock()
	defer c.mu.Unlock()
	k := peerKey(u)
	if _, ok := c.links[k]; ok {
		return fmt.Errorf("already active")
	}
	c.links[k] = true
	c.adds = append(c.adds, k)
	if len(c.links) > c.max {
		c.max = len(c.links)
	}
	return nil
}
func (c *fakePeerCore) RemovePeer(u *url.URL, _ string) error {
	k := peerKey(u)
	// Simulate asynchronous removal, leaving a down link registered.
	c.mu.Lock()
	c.links[k] = false
	c.mu.Unlock()
	go func() { time.Sleep(25 * time.Millisecond); c.mu.Lock(); delete(c.links, k); c.mu.Unlock() }()
	return nil
}
func (c *fakePeerCore) GetPeers() []core.PeerInfo {
	c.mu.Lock()
	defer c.mu.Unlock()
	out := []core.PeerInfo{}
	for k, up := range c.links {
		out = append(out, core.PeerInfo{URI: k, Up: up})
	}
	return out
}
func waitFor(t *testing.T, check func() bool) {
	t.Helper()
	until := time.Now().Add(time.Second)
	for time.Now().Before(until) {
		if check() {
			return
		}
		time.Sleep(time.Millisecond)
	}
	t.Fatal("condition timed out")
}
func TestTwoPeerFailover(t *testing.T) {
	c := &fakePeerCore{links: map[string]bool{}}
	f, err := newSinglePeer(c, []string{"tls://p1:1", "tls://p2:1", "tls://p3:1", "tls://p4:1"}, "", nil)
	if err != nil {
		t.Fatal(err)
	}
	f.timing = failoverTiming{2 * time.Millisecond, 20 * time.Millisecond, 8 * time.Millisecond, 25 * time.Millisecond, 80 * time.Millisecond}
	ctx, cancel := context.WithCancel(context.Background())
	done := make(chan struct{})
	go func() { defer close(done); f.run(ctx) }()
	defer func() { cancel(); <-done }()
	waitFor(t, func() bool { c.mu.Lock(); defer c.mu.Unlock(); return len(c.adds) == 2 })
	time.Sleep(40 * time.Millisecond)
	c.mu.Lock()
	if len(c.adds) != 2 {
		t.Error("healthy links rotated")
	}
	c.links["tls://p1:1"] = false
	c.mu.Unlock()
	waitFor(t, func() bool { c.mu.Lock(); defer c.mu.Unlock(); return len(c.adds) >= 3 })
	c.mu.Lock()
	defer c.mu.Unlock()
	if c.max > 2 {
		t.Errorf("peak links: %d", c.max)
	}
	if !c.links["tls://p2:1"] || !c.links["tls://p3:1"] {
		t.Error("healthy peer lost or backup did not start")
	}
}
func TestPeerCapAndDedup(t *testing.T) {
	raw := []string{"tls://p1:1?sni=example.com", "tls://p1:1?sni=example.org", "tcp://not-tls:1"}
	for i := 2; i <= 10; i++ {
		raw = append(raw, fmt.Sprintf("tls://p%d:1", i))
	}
	c := &fakePeerCore{links: map[string]bool{}}
	f, err := newSinglePeer(c, raw, "", nil)
	if err != nil || len(f.peers) != 7 {
		t.Fatalf("expected 7 distinct TLS peers, got %v %v", f, err)
	}
}
