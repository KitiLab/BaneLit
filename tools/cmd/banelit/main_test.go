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

func TestPackageBundlesPerOS(t *testing.T) {
	dir := t.TempDir()
	for _, tc := range []struct {
		osName string
		expect string
	}{
		{"darwin", "Demo.app/Contents/Info.plist"},
		{"linux", "Demo-linux.tar.gz"},
		{"windows", "Demo-windows.zip"},
	} {
		if _, err := packageBundle(tc.osName, "Demo", []byte("BIN"), dir); err != nil {
			t.Fatalf("packageBundle(%s): %v", tc.osName, err)
		}
		if _, err := os.Stat(filepath.Join(dir, tc.expect)); err != nil {
			t.Fatalf("missing %s: %v", tc.expect, err)
		}
	}
}
