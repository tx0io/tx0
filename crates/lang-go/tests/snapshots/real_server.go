// Package server serves a small key-value store over HTTP.
package server

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"sync"
	"time"
)

var ErrNotFound = errors.New("not found")

type Store struct {
	mu   sync.RWMutex
	data map[string][]byte
	ttl  time.Duration
}

func New(ttl time.Duration) *Store {
	return &Store{data: make(map[string][]byte), ttl: ttl}
}

func (s *Store) Get(key string) ([]byte, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	v, ok := s.data[key]
	if !ok {
		return nil, ErrNotFound
	}
	return v, nil
}

func (s *Store) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	ctx, cancel := context.WithTimeout(r.Context(), 2*time.Second)
	defer cancel()
	switch r.Method {
	case http.MethodGet:
		v, err := s.Get(r.URL.Path[1:])
		if errors.Is(err, ErrNotFound) {
			http.Error(w, err.Error(), http.StatusNotFound)
			return
		}
		_ = json.NewEncoder(w).Encode(map[string]any{"value": string(v)})
	default:
		w.WriteHeader(http.StatusMethodNotAllowed)
	}
	select {
	case <-ctx.Done():
	default:
	}
}
