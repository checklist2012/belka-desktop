package main

import (
	"context"
	"errors"
	"net"
	"net/url"
	"sync"
	"time"

	"github.com/yggdrasil-network/yggdrasil-go/src/core"
)

const maxActivePeers = 2
const maxReservePeers = 7

type peerCore interface {
	AddPeer(*url.URL, string) error
	RemovePeer(*url.URL, string) error
	GetPeers() []core.PeerInfo
}
type failoverTiming struct{ poll, startup, lost, stable, cooldown time.Duration }

var leafTiming = failoverTiming{time.Second, 12 * time.Second, 4 * time.Second, 45 * time.Second, 15 * time.Second}

type managedPeer struct {
	uri                    *url.URL
	started, down, upSince time.Time
	removing               bool
}
type singlePeer struct {
	core          peerCore
	peers         []*url.URL
	timing        failoverTiming
	mu            sync.Mutex
	generation    uint64
	current, last string
	failures      int
	lastFailure   time.Time
	remember      func(string)
}

func peerKey(u *url.URL) string {
	copy := *u
	copy.RawQuery = ""
	copy.ForceQuery = false
	return copy.String()
}
func newSinglePeer(c peerCore, raw []string, preferred string, remember func(string)) (*singlePeer, error) {
	if preferred != "" {
		for i, p := range raw {
			if p == preferred {
				raw = append(append([]string{}, raw[i:]...), raw[:i]...)
				break
			}
		}
	}
	f := &singlePeer{core: c, timing: leafTiming, remember: remember}
	seen := map[string]bool{}
	for _, s := range raw {
		u, err := url.Parse(s)
		if err != nil || u.Host == "" || u.Scheme != "tls" {
			continue
		}
		key := peerKey(u)
		if seen[key] {
			continue
		}
		seen[key] = true
		f.peers = append(f.peers, u)
		if len(f.peers) == maxReservePeers {
			break
		}
	}
	if len(f.peers) == 0 {
		return nil, errors.New("no usable Yggdrasil peers")
	}
	return f, nil
}

func (f *singlePeer) snapshot() uint64 {
	f.mu.Lock()
	defer f.mu.Unlock()
	return f.generation
}
func (f *singlePeer) lastGood() string {
	f.mu.Lock()
	defer f.mu.Unlock()
	return f.last
}
func (f *singlePeer) observe(gen uint64, err error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if gen != f.generation || f.current == "" {
		return
	}
	if err == nil {
		f.failures = 0
		f.lastFailure = time.Time{}
		if f.last != f.current {
			f.last = f.current
			if f.remember != nil {
				f.remember(f.last)
			}
		}
		return
	}
	var e net.Error
	if errors.Is(err, context.Canceled) || (!errors.Is(err, context.DeadlineExceeded) && !(errors.As(err, &e) && e.Timeout())) {
		return
	}
	now := time.Now()
	if now.Sub(f.lastFailure) < time.Second {
		return
	}
	if now.Sub(f.lastFailure) > 45*time.Second {
		f.failures = 0
	}
	f.failures++
	f.lastFailure = now
}
func (f *singlePeer) wait(ctx context.Context, d time.Duration) bool {
	t := time.NewTimer(d)
	defer t.Stop()
	select {
	case <-ctx.Done():
		return false
	case <-t.C:
		return true
	}
}

// At most two registered links including in-flight and retiring links.
// Never remove a healthy peer just to return to a higher-priority one.
func (f *singlePeer) run(ctx context.Context) {
	active := map[string]*managedPeer{}
	retry := map[string]time.Time{}
	next := 0
	defer func() {
		for _, p := range active {
			_ = f.core.RemovePeer(p.uri, "")
		}
	}()
	for ctx.Err() == nil {
		now := time.Now()
		status := map[string]bool{}
		for _, p := range f.core.GetPeers() {
			status[p.URI] = p.Up && !p.Inbound
		}
		f.mu.Lock()
		bad := f.failures >= 2
		f.mu.Unlock()
		primary := ""
		rotated := false
		for _, u := range f.peers {
			key := peerKey(u)
			p, ok := active[key]
			if !ok {
				continue
			}
			up, exists := status[key]
			if p.removing {
				if !exists {
					delete(active, key)
				}
				continue
			}
			if up {
				if p.upSince.IsZero() {
					p.upSince = now
				}
				p.down = time.Time{}
				if primary == "" {
					primary = p.uri.String()
				}
			} else if p.down.IsZero() {
				p.down = now
			}
			broken := (!up && now.Sub(p.started) >= f.timing.startup && (p.upSince.IsZero() || now.Sub(p.down) >= f.timing.lost))
			if !up && !p.upSince.IsZero() && now.Sub(p.down) >= f.timing.lost {
				broken = true
			}
			// A link may be up while the server is unreachable. Replace only one
			// link per pair of timeouts and keep the other connected.
			if !broken && bad && !rotated && now.Sub(p.started) >= f.timing.startup {
				broken = true
				rotated = true
			}
			if broken {
				_ = f.core.RemovePeer(p.uri, "")
				p.removing = true
				retry[key] = now.Add(f.timing.cooldown)
				f.mu.Lock()
				f.generation++
				f.failures = 0
				f.mu.Unlock()
				bad = false
			}
		}
		f.mu.Lock()
		f.current = primary
		f.mu.Unlock()
		// Include any link that has not yet been removed from the core.
		occupied := len(active)
		for key := range status {
			if _, ok := active[key]; !ok {
				occupied++
			}
		}
		for checked := 0; checked < len(f.peers) && occupied < maxActivePeers; checked++ {
			if ctx.Err() != nil {
				return
			}
			u := f.peers[next]
			next = (next + 1) % len(f.peers)
			key := peerKey(u)
			if _, ok := active[key]; ok {
				continue
			}
			if now.Before(retry[key]) {
				continue
			}
			if err := f.core.AddPeer(u, ""); err != nil {
				retry[key] = now.Add(f.timing.cooldown)
				continue
			}
			active[key] = &managedPeer{uri: u, started: now}
			occupied++
			f.mu.Lock()
			f.generation++
			f.failures = 0
			f.mu.Unlock()
		}
		if !f.wait(ctx, f.timing.poll) {
			return
		}
	}
}
