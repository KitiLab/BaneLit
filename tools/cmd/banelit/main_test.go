package main

import (
	"crypto/sha256"
	"encoding/hex"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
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

func TestNewPreactTemplateOffline(t *testing.T) {
	dir := filepath.Join(t.TempDir(), "my-preact")
	if err := cmdNew([]string{"--template", "preact", dir}); err != nil {
		t.Fatalf("cmdNew --template preact failed: %v", err)
	}
	for _, rel := range []string{
		"index.html",
		"app.js",
		"components/TodoItem.js",
		"components/FilterBar.js",
		"vendor/preact.module.js",
		"vendor/hooks.module.js",
		"vendor/PREACT_LICENSE.txt",
	} {
		if _, err := os.Stat(filepath.Join(dir, rel)); err != nil {
			t.Fatalf("missing %s: %v", rel, err)
		}
	}
}

func TestCollectModulesExcludesUnreferencedSecret(t *testing.T) {
	dir := t.TempDir()
	html := `<!DOCTYPE html><html><head>
<script type="importmap">{"imports":{"lib":"./vendor/lib.js"}}</script>
</head><body>
<script type="module" src="./app.js"></script>
</body></html>`
	_ = os.MkdirAll(filepath.Join(dir, "vendor"), 0o755)
	_ = os.WriteFile(filepath.Join(dir, "index.html"), []byte(html), 0o644)
	_ = os.WriteFile(filepath.Join(dir, "app.js"), []byte(`import { x } from "lib"; import "./used.js"; console.log(x);`), 0o644)
	_ = os.WriteFile(filepath.Join(dir, "used.js"), []byte(`export const y = 1;`), 0o644)
	_ = os.WriteFile(filepath.Join(dir, "vendor", "lib.js"), []byte(`export const x = 2;`), 0o644)
	_ = os.WriteFile(filepath.Join(dir, "secret.js"), []byte(`export const API_KEY = "do-not-bundle";`), 0o644)

	mods, err := collectModules(filepath.Join(dir, "index.html"))
	if err != nil {
		t.Fatalf("collectModules failed: %v", err)
	}
	got := map[string]bool{}
	for _, m := range mods {
		got[m.name] = true
	}
	for _, want := range []string{"app.js", "used.js", "vendor/lib.js"} {
		if !got[want] {
			t.Fatalf("expected %s in bundle, got %v", want, got)
		}
	}
	if got["secret.js"] {
		t.Fatalf("unreferenced secret.js must not be bundled, got %v", got)
	}
}

func TestPackageBundlesPerOS(t *testing.T) {
	dir := t.TempDir()
	for _, tc := range []struct {
		osName string
		target string
		expect string
	}{
		{"darwin", "darwin-arm64", "Demo-darwin-arm64.app/Contents/Info.plist"},
		{"linux", "linux-arm64", "Demo-linux-arm64.tar.gz"},
		{"windows", "windows-amd64", "Demo-windows-amd64.zip"},
	} {
		if _, err := packageBundle(tc.osName, tc.target, "Demo", []byte("BIN"), dir); err != nil {
			t.Fatalf("packageBundle(%s): %v", tc.target, err)
		}
		if _, err := os.Stat(filepath.Join(dir, tc.expect)); err != nil {
			t.Fatalf("missing %s: %v", tc.expect, err)
		}
		// Second call with same target must fail instead of overwriting
		if _, err := packageBundle(tc.osName, tc.target, "Demo", []byte("BIN"), dir); err == nil {
			t.Fatalf("expected overwrite error for %s", tc.target)
		}
	}
	icns, err := os.ReadFile(filepath.Join(dir, "Demo-darwin-arm64.app/Contents/Resources/icon.icns"))
	if err != nil || string(icns[:4]) != "icns" {
		t.Fatalf("expected valid icon.icns in Demo-darwin-arm64.app, err=%v", err)
	}
	plist, _ := os.ReadFile(filepath.Join(dir, "Demo-darwin-arm64.app/Contents/Info.plist"))
	if !strings.Contains(string(plist), "<key>CFBundleIconFile</key><string>icon</string>") {
		t.Fatalf("expected CFBundleIconFile in Info.plist")
	}
}

func TestInlineLocalStylesheets(t *testing.T) {
	dir := t.TempDir()
	_ = os.WriteFile(filepath.Join(dir, "app.css"), []byte("body { color: red; }"), 0o644)
	htmlPath := filepath.Join(dir, "index.html")
	html := `<html><head><link rel="stylesheet" href="./app.css"></head><body></body></html>`
	_ = os.WriteFile(htmlPath, []byte(html), 0o644)

	out, err := inlineLocalStylesheets(htmlPath, []byte(html))
	if err != nil {
		t.Fatalf("inlineLocalStylesheets failed: %v", err)
	}
	if !strings.Contains(string(out), "<style>\nbody { color: red; }\n</style>") {
		t.Fatalf("expected inlined CSS, got %s", string(out))
	}
}

func TestPackageDebArchive(t *testing.T) {
	dir := t.TempDir()
	deb, err := buildDEB("linux-amd64", "MyApp", []byte("ELF_BIN"), dir)
	if err != nil {
		t.Fatalf("buildDEB failed: %v", err)
	}
	if _, err := buildDEB("linux-amd64", "MyApp", []byte("ELF_BIN"), dir); err == nil {
		t.Fatal("expected buildDEB overwrite collision error")
	}
	raw, err := os.ReadFile(deb)
	if err != nil {
		t.Fatalf("read deb: %v", err)
	}
	s := string(raw)
	if !strings.HasPrefix(s, "!<arch>\n") || !strings.Contains(s, "debian-binary") || !strings.Contains(s, "control.tar.gz") || !strings.Contains(s, "data.tar.gz") {
		t.Fatalf("invalid .deb archive structure")
	}
}

func TestDirMaxModTime(t *testing.T) {
	dir := t.TempDir()
	_ = os.WriteFile(filepath.Join(dir, "App.jsx"), []byte("export default 1;"), 0o644)
	mt, err := dirMaxModTime(dir)
	if err != nil || mt.IsZero() {
		t.Fatalf("expected non-zero modtime for App.jsx, got %v err=%v", mt, err)
	}
}

func TestResolveFontsOptionAndWarnings(t *testing.T) {
	dir := t.TempDir()
	appPath := filepath.Join(dir, "index.html")
	_ = os.WriteFile(appPath, []byte(`<html><body><input type="text"/><p>한글</p></body></html>`), 0o644)
	_ = os.WriteFile(filepath.Join(dir, "banelit.json"), []byte(`{"fonts":"cjk"}`), 0o644)

	f, err := resolveFontsOption(appPath, "")
	if err != nil || f != "cjk" {
		t.Fatalf("expected manifest fonts=cjk, got %q err=%v", f, err)
	}
	f2, err := resolveFontsOption(appPath, "default")
	if err != nil || f2 != "" {
		t.Fatalf("expected CLI override default->\"\", got %q err=%v", f2, err)
	}
	if _, err := resolveFontsOption(appPath, "bogus"); err == nil {
		t.Fatal("expected error for unknown --fonts")
	}

	raw, _ := os.ReadFile(appPath)
	ws := collectMissingGlyphWarnings(appPath, raw, nil, "")
	if len(ws) != 2 {
		t.Fatalf("expected 2 warnings (pack + input), got %v", ws)
	}
	if wsCjk := collectMissingGlyphWarnings(appPath, raw, nil, "cjk"); len(wsCjk) != 0 {
		t.Fatalf("expected 0 warnings with --fonts cjk, got %v", wsCjk)
	}
	autoFeats := cargoFeaturesForFonts("auto", []byte(`<p>한글 مرحبا नमस्ते ไทย 😀 ∑</p>`), nil)
	for _, want := range []string{"font-cjk-kr", "font-arabic", "font-indic", "font-thai", "font-math", "font-emoji"} {
		if !strings.Contains(autoFeats, want) {
			t.Fatalf("auto features %q missing %q", autoFeats, want)
		}
	}
	if allFeats := cargoFeaturesForFonts("all", raw, nil); allFeats != "font-all" {
		t.Fatalf("expected font-all, got %q", allFeats)
	}
	if fbFeats := cargoFeaturesForFonts("cjk-kr,system-fallback", raw, nil); fbFeats != "font-cjk-kr,system-fallback" {
		t.Fatalf("expected font-cjk-kr,system-fallback, got %q", fbFeats)
	}

	files, sysFb, err := resolveFontFiles("cjk-kr,system-fallback", raw, nil)
	if err != nil || !sysFb || len(files) != 1 || !strings.HasSuffix(files[0], "NotoSansKR-Regular.ttf") {
		t.Fatalf("unexpected resolveFontFiles: files=%v sysFb=%v err=%v", files, sysFb, err)
	}
}

func TestDownloadVerifiedRuntimeChecksSHA256(t *testing.T) {
	payload := []byte("fake-runtime-binary")
	sum := sha256.Sum256(payload)
	sums := hex.EncodeToString(sum[:]) + "  banelit-runtime-linux-arm64\n"
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/SHA256SUMS":
			_, _ = w.Write([]byte(sums))
		case "/banelit-runtime-linux-arm64":
			_, _ = w.Write(payload)
		default:
			http.NotFound(w, r)
		}
	}))
	defer srv.Close()

	t.Setenv("HOME", t.TempDir())
	t.Setenv("BANELIT_RELEASE_BASE_URL", srv.URL)
	got, err := downloadVerifiedRuntime("linux-arm64", "")
	if err != nil {
		t.Fatalf("downloadVerifiedRuntime failed: %v", err)
	}
	b, _ := os.ReadFile(got)
	if string(b) != string(payload) {
		t.Fatalf("cached runtime mismatch")
	}

	// Tampered SHA256 must fail
	if err := verifySHA256FromSums([]byte(strings.Repeat("0", 64)+"  banelit-runtime-linux-arm64\n"), "banelit-runtime-linux-arm64", payload); err == nil {
		t.Fatal("expected checksum mismatch error")
	}
}

func TestHelpTextAndUnifiedCommands(t *testing.T) {
	h := helpText()
	for _, want := range []string{"Examples:", "banelit shoot", "banelit render", "banelit run", "banelit inspect", "--target", "--fonts"} {
		if !strings.Contains(h, want) {
			t.Fatalf("helpText missing %q", want)
		}
	}
}
