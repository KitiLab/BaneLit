package main

import (
	"os"
	"path/filepath"
	"testing"
)

func TestNewScaffoldsValidApp(t *testing.T) {
	dir := filepath.Join(t.TempDir(), "hello")
	if err := cmdNew([]string{dir}); err != nil {
		t.Fatalf("cmdNew failed: %v", err)
	}
	if _, err := os.Stat(filepath.Join(dir, "index.html")); err != nil {
		t.Fatalf("missing index.html: %v", err)
	}
}
