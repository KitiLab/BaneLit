package main

import (
	"archive/tar"
	"archive/zip"
	"bytes"
	"compress/gzip"
	"crypto/sha256"
	"embed"
	"encoding/binary"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"io/fs"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"time"
	"unicode"
)

const appFooterMagic = "BANELIT!"
const pkgFooterMagic = "BLPKG01!"
const pkg2FooterMagic = "BLPKG02!"

var cliVersion = "dev"

//go:embed all:templates/preact
var preactTemplateFS embed.FS

//go:embed icon.png
var appIconPNG []byte

func main() {
	if len(os.Args) < 2 {
		usage()
	}
	var err error
	switch os.Args[1] {
	case "new":
		err = cmdNew(os.Args[2:])
	case "dev":
		err = cmdDev(os.Args[2:])
	case "build":
		err = cmdBuild(os.Args[2:])
	case "package":
		err = cmdPackage(os.Args[2:])
	case "bench":
		err = cmdBench(os.Args[2:])
	case "size":
		err = cmdSize(os.Args[2:])
	case "check":
		if len(os.Args) > 2 {
			err = cmdForwardRuntime("check", os.Args[2:])
		} else {
			err = cmdCheck()
		}
	case "test":
		if len(os.Args) > 2 {
			err = cmdForwardRuntime("test", os.Args[2:])
		} else {
			err = cmdTest()
		}
	case "run", "render", "layout", "inspect", "shoot", "replay", "update", "bench-rows":
		err = cmdForwardRuntime(os.Args[1], os.Args[2:])
	case "uninstall":
		err = cmdUninstall()
	case "--help", "-h", "help":
		fmt.Print(helpText())
	case "--version", "version":
		fmt.Printf("banelit %s\n", cliVersion)
	default:
		usage()
	}
	if err != nil {
		fmt.Fprintf(os.Stderr, "error: %v\n", err)
		os.Exit(1)
	}
}

func helpText() string {
	return `BaneLit — lightweight HTML/CSS/JS desktop app runtime

Usage:
  banelit <command> [options]

Project & Packaging Commands:
  new [--template preact] <dir>          Scaffold a new BaneLit app
  dev <app.html> [--fonts ...]           Run app with hot reload & dev warnings
  build <app.html> [options]             Build standalone executable
    --fonts <pack,...|auto|all|system-fallback>
    --target <os-arch>                   Cross-package using verified runtime
    -o <out>                             Output binary path
  package <app.html> [options]           Package OS bundle (.app/.dmg/.deb/.zip)
    --name <Name> --os <os> --target <os-arch> --format <dmg|deb> --fonts <...> -o <dir>
  uninstall                              Remove ~/.banelit installation

Runtime & Inspection Commands (no Rust/Go required):
  run <app.html> [--headless] [-o out.png] [--record trace] [--replay trace]
  render <app.html> -o <out.png> [--width W] [--height H]
  shoot <app.html> [--steps steps.json] [-o dir] [--width W] [--height H]
  inspect <app.html> [--json]
  check <file.html|dir>...
  test <file.html> [--click-role R --click-label L] [--type-role R --type-label L --text T] [--expect-role R --expect-label L]
  layout <file.html> [width] [height]
  replay <file.html> <trace.log>
  bench-rows [N]
  --version | --help

Examples:
  banelit new my-app
  banelit dev my-app/index.html --fonts auto
  banelit run my-app/index.html
  banelit build my-app/index.html --fonts cjk-kr -o my-app-bin
  banelit build my-app/index.html --target linux-arm64 -o my-app-linux
  banelit package my-app/index.html --name MyApp --fonts all -o dist
  banelit render my-app/index.html -o preview.png
  banelit shoot my-app/index.html --steps steps.json -o shots
  banelit inspect my-app/index.html --json
`
}

func usage() {
	fmt.Fprint(os.Stderr, helpText())
	os.Exit(2)
}

func cmdNew(args []string) error {
	template := ""
	dir := ""
	for i := 0; i < len(args); i++ {
		if args[i] == "--template" && i+1 < len(args) {
			template = args[i+1]
			i++
		} else if dir == "" {
			dir = args[i]
		}
	}
	if dir == "" {
		return fmt.Errorf("usage: banelit-tool new [--template preact] <dir>")
	}
	if template == "preact" {
		return fs.WalkDir(preactTemplateFS, "templates/preact", func(p string, d fs.DirEntry, err error) error {
			if err != nil {
				return err
			}
			rel := strings.TrimPrefix(p, "templates/preact")
			rel = strings.TrimPrefix(rel, "/")
			dst := filepath.Join(dir, rel)
			if d.IsDir() {
				return os.MkdirAll(dst, 0o755)
			}
			data, err := preactTemplateFS.ReadFile(p)
			if err != nil {
				return err
			}
			return os.WriteFile(dst, data, 0o644)
		})
	} else if template != "" {
		return fmt.Errorf("unknown template %q (supported: preact)", template)
	}
	if err := os.MkdirAll(dir, 0o755); err != nil {
		return err
	}
	html := `<!DOCTYPE html>
<html>
<head>
<title>` + filepath.Base(dir) + `</title>
<style>
.card {
  width: 480px;
  margin: 40px auto;
  padding: 24px;
  background-color: #f4f6f8;
  border: 1px solid #d0d7de;
  border-radius: 8px;
}
h1 { margin-bottom: 12px; color: #112233; }
p { color: #445566; margin-bottom: 16px; }
.btn { padding: 8px 16px; background-color: #2b6cb0; color: white; border-radius: 6px; }
</style>
</head>
<body>
  <div class="card">
    <h1>Hello, BaneLit</h1>
    <p id="msg">The bane of bloated apps.</p>
    <button id="btn" class="btn">Click me</button>
  </div>
<script>
let count = 0;
document.getElementById("btn").addEventListener("click", () => {
  count++;
  document.getElementById("msg").textContent = "Clicked " + count + " times";
});
</script>
</body>
</html>
`
	return os.WriteFile(filepath.Join(dir, "index.html"), []byte(html), 0o644)
}

func repoRoot() string {
	dir, _ := os.Getwd()
	for {
		if _, err := os.Stat(filepath.Join(dir, "Cargo.toml")); err == nil {
			return dir
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			return "."
		}
		dir = parent
	}
}

func runCmd(name string, args ...string) error {
	cmd := exec.Command(name, args...)
	cmd.Dir = repoRoot()
	cmd.Stdout = os.Stdout
	cmd.Stderr = os.Stderr
	cmd.Stdin = os.Stdin
	return cmd.Run()
}

var validFontPacks = map[string]string{
	"latin":                     "",
	"default":                   "",
	"cjk":                       "cjk",
	"cjk-sc":                    "font-cjk-sc",
	"cjk-tc":                    "font-cjk-tc",
	"cjk-jp":                    "font-cjk-jp",
	"cjk-kr":                    "font-cjk-kr",
	"emoji":                     "font-emoji",
	"arabic":                    "font-arabic",
	"hebrew":                    "font-hebrew",
	"indic":                     "font-indic",
	"devanagari":                "font-indic",
	"thai":                      "font-thai",
	"cyrillic-greek-vietnamese": "font-cyrillic-greek-vietnamese",
	"symbols":                   "font-symbols",
	"math":                      "font-math",
	"system-fallback":           "system-fallback",
	"all":                       "font-all",
}

func resolveFontsOption(appPath, cliFonts string) (string, error) {
	fonts := cliFonts
	if fonts == "" {
		manifestPath := filepath.Join(filepath.Dir(appPath), "banelit.json")
		if raw, err := os.ReadFile(manifestPath); err == nil {
			var m struct {
				Fonts string `json:"fonts"`
			}
			if jerr := json.Unmarshal(raw, &m); jerr != nil {
				return "", fmt.Errorf("invalid %s: %w", manifestPath, jerr)
			}
			fonts = m.Fonts
		}
	}
	fonts = strings.ToLower(strings.TrimSpace(fonts))
	if fonts == "" || fonts == "default" || fonts == "latin" {
		return "", nil
	}
	if fonts == "auto" || fonts == "all" {
		return fonts, nil
	}
	var cleaned []string
	for _, part := range strings.Split(fonts, ",") {
		p := strings.TrimSpace(part)
		if p == "" {
			continue
		}
		if _, ok := validFontPacks[p]; !ok {
			return "", fmt.Errorf("unknown font pack %q (valid: latin, cjk, cjk-sc, cjk-tc, cjk-jp, cjk-kr, emoji, arabic, hebrew, indic, thai, cyrillic-greek-vietnamese, symbols, math, system-fallback, all, auto)", p)
		}
		cleaned = append(cleaned, p)
	}
	return strings.Join(cleaned, ","), nil
}

func detectUsedFontPacks(htmlBytes []byte, mods []moduleEntry) []string {
	seen := map[string]bool{}
	scan := func(s string) {
		for _, r := range s {
			switch {
			case (r >= 0xAC00 && r <= 0xD7AF) || (r >= 0x3130 && r <= 0x318F) || (r >= 0x1100 && r <= 0x11FF):
				seen["cjk-kr"] = true
			case (r >= 0x3040 && r <= 0x30FF):
				seen["cjk-jp"] = true
			case (r >= 0x4E00 && r <= 0x9FFF) || (r >= 0x3400 && r <= 0x4DBF):
				seen["cjk-sc"] = true
			case (r >= 0x0600 && r <= 0x06FF) || (r >= 0x0750 && r <= 0x077F) || (r >= 0x08A0 && r <= 0x08FF) || (r >= 0xFB50 && r <= 0xFEFF):
				seen["arabic"] = true
			case r >= 0x0590 && r <= 0x05FF:
				seen["hebrew"] = true
			case r >= 0x0900 && r <= 0x0D7F:
				seen["indic"] = true
			case r >= 0x0E00 && r <= 0x0E7F:
				seen["thai"] = true
			case (r >= 0x0370 && r <= 0x052F) || (r >= 0x1E00 && r <= 0x1EFF):
				seen["cyrillic-greek-vietnamese"] = true
			case (r >= 0x2200 && r <= 0x22FF) || (r >= 0x2A00 && r <= 0x2AFF) || (r >= 0x1D400 && r <= 0x1D7FF):
				seen["math"] = true
			case (r >= 0x2190 && r <= 0x21FF) || (r >= 0x2500 && r <= 0x27BF):
				seen["symbols"] = true
			case r >= 0x1F000 && r <= 0x1FAFF:
				seen["emoji"] = true
			}
		}
	}
	scan(string(htmlBytes))
	for _, m := range mods {
		scan(string(m.code))
	}
	order := []string{
		"cjk-sc", "cjk-tc", "cjk-jp", "cjk-kr", "arabic", "hebrew",
		"indic", "thai", "cyrillic-greek-vietnamese", "symbols", "math", "emoji",
	}
	var out []string
	for _, k := range order {
		if seen[k] {
			out = append(out, k)
		}
	}
	return out
}

func cargoFeaturesForFonts(fonts string, htmlBytes []byte, mods []moduleEntry) string {
	if fonts == "" {
		return ""
	}
	if fonts == "all" {
		return "font-all"
	}
	if fonts == "auto" {
		packs := detectUsedFontPacks(htmlBytes, mods)
		var feats []string
		for _, p := range packs {
			if f := validFontPacks[p]; f != "" {
				feats = append(feats, f)
			}
		}
		return strings.Join(feats, ",")
	}
	var feats []string
	seen := map[string]bool{}
	for _, part := range strings.Split(fonts, ",") {
		p := strings.TrimSpace(part)
		if f := validFontPacks[p]; f != "" && !seen[f] {
			seen[f] = true
			feats = append(feats, f)
		}
	}
	return strings.Join(feats, ",")
}

func collectMissingGlyphWarnings(appPath string, htmlBytes []byte, mods []moduleEntry, fonts string) []string {
	if fonts == "all" || fonts == "auto" || strings.Contains(fonts, "system-fallback") {
		return nil
	}
	enabled := map[string]bool{}
	for _, part := range strings.Split(fonts, ",") {
		p := strings.TrimSpace(part)
		if p == "cjk" {
			enabled["cjk-sc"] = true
			enabled["cjk-tc"] = true
			enabled["cjk-jp"] = true
			enabled["cjk-kr"] = true
		} else if p != "" {
			enabled[p] = true
		}
	}
	var warnings []string
	var missingPacks []string
	for _, p := range detectUsedFontPacks(htmlBytes, mods) {
		if !enabled[p] {
			missingPacks = append(missingPacks, p)
		}
	}
	if len(missingPacks) > 0 {
		warnings = append(warnings, fmt.Sprintf(
			"warning: %s uses glyphs requiring --fonts %s (or --fonts auto / all, or banelit.json {\"fonts\":%q})",
			appPath, strings.Join(missingPacks, ","), strings.Join(missingPacks, ","),
		))
	}
	htmlStr := string(htmlBytes)
	lowerHTML := strings.ToLower(htmlStr)
	hasInput := strings.Contains(lowerHTML, "<input") || strings.Contains(lowerHTML, "<textarea")
	if !hasInput {
		for _, m := range mods {
			lm := strings.ToLower(string(m.code))
			if strings.Contains(lm, "<input") || strings.Contains(lm, "<textarea") ||
				strings.Contains(lm, `"input"`) || strings.Contains(lm, `"textarea"`) {
				hasInput = true
				break
			}
		}
	}
	if hasInput && !enabled["cjk-kr"] && !enabled["cjk-sc"] {
		warnings = append(warnings, fmt.Sprintf(
			"warning: %s has text inputs (<input>/<textarea>) without CJK/script packs; user-typed non-Latin characters will lack glyphs (use --fonts cjk, --fonts all, or --fonts system-fallback)",
			appPath,
		))
	}
	_ = unicode.Han
	return warnings
}

var packFontFileMap = map[string][]string{
	"cjk-jp": {"MPLUS1p-Regular.ttf"},
	"cjk-sc": {"NotoSansSC-Regular.ttf"},
	"cjk-tc": {"NotoSansTC-Regular.ttf"},
	"cjk-kr": {"NotoSansKR-Regular.ttf"},
	"arabic": {"NotoSansArabic-Regular.ttf"},
	"hebrew": {"NotoSansHebrew-Regular.ttf"},
	"thai":   {"NotoSansThai-Regular.ttf"},
	"indic": {
		"NotoSansDevanagari-Regular.ttf",
		"NotoSansBengali-Regular.ttf",
		"NotoSansTamil-Regular.ttf",
		"NotoSansTelugu-Regular.ttf",
		"NotoSansGujarati-Regular.ttf",
		"NotoSansMalayalam-Regular.ttf",
		"NotoSansGurmukhi-Regular.ttf",
	},
	"emoji":                     {"NotoEmoji-Regular.ttf"},
	"cyrillic-greek-vietnamese": {"NotoSansExt-Regular.ttf"},
	"symbols":                   {"NotoSansSymbols2-Regular.ttf"},
	"math":                      {"NotoSansMath-Regular.ttf"},
}

func findFontsDir() string {
	var candidates []string
	if exe, err := os.Executable(); err == nil {
		exeDir := filepath.Dir(exe)
		candidates = append(candidates,
			filepath.Join(exeDir, "..", "fonts"),
			filepath.Join(exeDir, "fonts"),
		)
	}
	if home, err := os.UserHomeDir(); err == nil {
		candidates = append(candidates, filepath.Join(home, ".banelit", "fonts"))
	}
	candidates = append(candidates, filepath.Join(repoRoot(), "assets", "fonts"))
	for _, d := range candidates {
		if info, err := os.Stat(filepath.Join(d, "NotoSansKR-Regular.ttf")); err == nil && !info.IsDir() {
			return d
		}
	}
	return filepath.Join(repoRoot(), "assets", "fonts")
}

func resolveFontPacks(fonts string, htmlBytes []byte, mods []moduleEntry) ([]string, bool) {
	if fonts == "" {
		return nil, false
	}
	if fonts == "all" {
		return []string{
			"cjk-jp", "cjk-sc", "cjk-tc", "cjk-kr", "arabic", "hebrew",
			"thai", "indic", "emoji", "cyrillic-greek-vietnamese", "symbols", "math",
		}, false
	}
	if fonts == "auto" {
		return detectUsedFontPacks(htmlBytes, mods), false
	}
	var packs []string
	seen := map[string]bool{}
	sysFb := false
	addPack := func(p string) {
		if !seen[p] {
			seen[p] = true
			packs = append(packs, p)
		}
	}
	for _, part := range strings.Split(fonts, ",") {
		p := strings.TrimSpace(part)
		switch p {
		case "", "latin", "default":
		case "system-fallback":
			sysFb = true
		case "cjk":
			addPack("cjk-jp")
			addPack("cjk-sc")
			addPack("cjk-tc")
			addPack("cjk-kr")
		case "devanagari":
			addPack("indic")
		default:
			addPack(p)
		}
	}
	return packs, sysFb
}

func resolveFontFiles(fonts string, htmlBytes []byte, mods []moduleEntry) ([]string, bool, error) {
	packs, sysFb := resolveFontPacks(fonts, htmlBytes, mods)
	if len(packs) == 0 {
		return nil, sysFb, nil
	}
	fontsDir := findFontsDir()
	var files []string
	seen := map[string]bool{}
	for _, p := range packs {
		for _, fname := range packFontFileMap[p] {
			full := filepath.Join(fontsDir, fname)
			if _, err := os.Stat(full); err != nil {
				return nil, false, fmt.Errorf("missing font pack file %s (pack %q): %w", full, p, err)
			}
			if !seen[full] {
				seen[full] = true
				files = append(files, full)
			}
		}
	}
	return files, sysFb, nil
}

func resolveRuntimeBinary(target string) (string, error) {
	hostTarget := runtime.GOOS + "-" + runtime.GOARCH
	if target == "" {
		target = hostTarget
	}
	ext := ""
	if strings.HasPrefix(target, "windows-") {
		ext = ".exe"
	}
	if target == hostTarget {
		if exe, err := os.Executable(); err == nil {
			cand := filepath.Join(filepath.Dir(exe), "banelit-runtime"+ext)
			if _, err := os.Stat(cand); err == nil {
				return cand, nil
			}
		}
		if home, err := os.UserHomeDir(); err == nil {
			cand := filepath.Join(home, ".banelit", "bin", "banelit-runtime"+ext)
			if _, err := os.Stat(cand); err == nil {
				return cand, nil
			}
		}
		if _, err := os.Stat(filepath.Join(repoRoot(), "Cargo.toml")); err == nil {
			if err := runCmd("cargo", "build", "--release", "-p", "banelit-cli"); err != nil {
				return "", err
			}
			return filepath.Join(repoRoot(), "target", "release", "banelit"+ext), nil
		}
	}
	return downloadVerifiedRuntime(target, ext)
}

func releaseBaseURL() (string, string, error) {
	if base := strings.TrimRight(os.Getenv("BANELIT_RELEASE_BASE_URL"), "/"); base != "" {
		return base, "custom", nil
	}
	ver := os.Getenv("BANELIT_VERSION")
	if ver == "" && cliVersion != "" && cliVersion != "dev" {
		ver = cliVersion
	}
	if ver == "" {
		resp, err := http.Get("https://api.github.com/repos/KitiLab/BaneLit/releases?per_page=1")
		if err != nil {
			return "", "", fmt.Errorf("failed to query latest release: %w", err)
		}
		defer resp.Body.Close()
		if resp.StatusCode != 200 {
			return "", "", fmt.Errorf("GitHub releases API returned %d", resp.StatusCode)
		}
		var rels []struct {
			TagName string `json:"tag_name"`
		}
		if err := json.NewDecoder(resp.Body).Decode(&rels); err != nil || len(rels) == 0 {
			return "", "", fmt.Errorf("no releases found for KitiLab/BaneLit")
		}
		ver = rels[0].TagName
	}
	return "https://github.com/KitiLab/BaneLit/releases/download/" + ver, ver, nil
}

func httpGetBytes(url string) ([]byte, error) {
	resp, err := http.Get(url)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != 200 {
		return nil, fmt.Errorf("GET %s returned HTTP %d", url, resp.StatusCode)
	}
	return io.ReadAll(resp.Body)
}

func verifySHA256FromSums(sumsBytes []byte, assetName string, data []byte) error {
	sum := sha256.Sum256(data)
	got := hex.EncodeToString(sum[:])
	for _, line := range strings.Split(string(sumsBytes), "\n") {
		fields := strings.Fields(line)
		if len(fields) >= 2 && strings.TrimPrefix(fields[1], "*") == assetName {
			if !strings.EqualFold(fields[0], got) {
				return fmt.Errorf("checksum mismatch for %s: got %s want %s", assetName, got, fields[0])
			}
			return nil
		}
	}
	return fmt.Errorf("asset %s not listed in SHA256SUMS", assetName)
}

func downloadVerifiedRuntime(target, ext string) (string, error) {
	switch target {
	case "darwin-arm64", "darwin-amd64", "linux-amd64", "linux-arm64", "windows-amd64":
	default:
		return "", fmt.Errorf("unsupported target %q (supported: darwin-arm64, darwin-amd64, linux-amd64, linux-arm64, windows-amd64)", target)
	}
	base, ver, err := releaseBaseURL()
	if err != nil {
		return "", err
	}
	home, err := os.UserHomeDir()
	if err != nil {
		return "", err
	}
	cacheDir := filepath.Join(home, ".banelit", "runtimes", ver)
	assetName := "banelit-runtime-" + target + ext
	cached := filepath.Join(cacheDir, assetName)
	if _, err := os.Stat(cached); err == nil {
		return cached, nil
	}
	sumsBytes, err := httpGetBytes(base + "/SHA256SUMS")
	if err != nil {
		return "", fmt.Errorf("download SHA256SUMS: %w", err)
	}
	binBytes, err := httpGetBytes(base + "/" + assetName)
	if err != nil {
		return "", fmt.Errorf("download %s: %w", assetName, err)
	}
	if err := verifySHA256FromSums(sumsBytes, assetName, binBytes); err != nil {
		return "", err
	}
	if err := os.MkdirAll(cacheDir, 0o755); err != nil {
		return "", err
	}
	tmp := cached + ".tmp"
	if err := os.WriteFile(tmp, binBytes, 0o755); err != nil {
		return "", err
	}
	if err := os.Rename(tmp, cached); err != nil {
		_ = os.Remove(tmp)
		return "", err
	}
	return cached, nil
}

func cmdForwardRuntime(subcmd string, args []string) error {
	rtBin, err := resolveRuntimeBinary("")
	if err != nil {
		return err
	}
	cmdArgs := append([]string{subcmd}, args...)
	cmd := exec.Command(rtBin, cmdArgs...)
	cmd.Stdout = os.Stdout
	cmd.Stderr = os.Stderr
	cmd.Stdin = os.Stdin
	return cmd.Run()
}

func cmdUninstall() error {
	home, err := os.UserHomeDir()
	if err != nil {
		return err
	}
	dir := filepath.Join(home, ".banelit")
	if _, err := os.Stat(dir); os.IsNotExist(err) {
		fmt.Println("banelit is not installed in", dir)
		return nil
	}
	if err := os.RemoveAll(dir); err != nil {
		return err
	}
	fmt.Println("uninstalled", dir)
	return nil
}

func cmdDev(args []string) error {
	if len(args) < 1 {
		return fmt.Errorf("usage: banelit dev <app.html> [--fonts <pack,...|auto|all|system-fallback>]")
	}
	appPath := args[0]
	if _, err := os.Stat(appPath); err != nil && !filepath.IsAbs(appPath) {
		appPath = filepath.Join(repoRoot(), appPath)
	}
	cliFonts := ""
	for i := 1; i < len(args); i++ {
		if args[i] == "--fonts" && i+1 < len(args) {
			cliFonts = args[i+1]
			i++
		} else if strings.HasPrefix(args[i], "--fonts=") {
			cliFonts = strings.TrimPrefix(args[i], "--fonts=")
		}
	}
	fonts, err := resolveFontsOption(appPath, cliFonts)
	if err != nil {
		return err
	}
	var rawHTML []byte
	var mods []moduleEntry
	if raw, rerr := os.ReadFile(appPath); rerr == nil {
		rawHTML = raw
		mods, _ = collectModules(appPath)
		for _, w := range collectMissingGlyphWarnings(appPath, rawHTML, mods, fonts) {
			fmt.Fprintln(os.Stderr, w)
		}
	}
	fontFiles, sysFb, err := resolveFontFiles(fonts, rawHTML, mods)
	if err != nil {
		return err
	}
	runtimeBin := ""
	if exe, err := os.Executable(); err == nil {
		cand := filepath.Join(filepath.Dir(exe), "banelit-runtime")
		if runtime.GOOS == "windows" {
			cand += ".exe"
		}
		if _, err := os.Stat(cand); err == nil {
			runtimeBin = cand
		}
	}
	appDir := filepath.Dir(appPath)
	for {
		lastMod, err := dirMaxModTime(appDir)
		if err != nil {
			return err
		}
		var cmd *exec.Cmd
		if runtimeBin != "" {
			cmd = exec.Command(runtimeBin, "run", appPath)
		} else {
			cmd = exec.Command("cargo", "run", "-p", "banelit-cli", "--", "run", appPath)
			cmd.Dir = repoRoot()
		}
		env := append(os.Environ(), "BANELIT_DEV=1")
		if len(fontFiles) > 0 {
			env = append(env, "BANELIT_FONT_FILES="+strings.Join(fontFiles, string(os.PathListSeparator)))
		}
		if sysFb {
			env = append(env, "BANELIT_SYSTEM_FALLBACK=1")
		}
		cmd.Env = env
		cmd.Stdout = os.Stdout
		cmd.Stderr = os.Stderr
		if err := cmd.Start(); err != nil {
			return err
		}
		done := make(chan error, 1)
		go func() { done <- cmd.Wait() }()

		reloaded := false
		for !reloaded {
			select {
			case err := <-done:
				return err
			case <-time.After(500 * time.Millisecond):
				if cur, err := dirMaxModTime(appDir); err == nil && cur.After(lastMod) {
					_ = cmd.Process.Kill()
					<-done
					reloaded = true
				}
			}
		}
	}
}

func buildBundledBytes(appPath, fonts, target string) ([]byte, error) {
	rawBytes, err := os.ReadFile(appPath)
	if err != nil {
		return nil, err
	}
	appBytes, err := inlineLocalStylesheets(appPath, rawBytes)
	if err != nil {
		return nil, err
	}

	mods, err := collectModules(appPath)
	if err != nil {
		return nil, err
	}
	for _, w := range collectMissingGlyphWarnings(appPath, appBytes, mods, fonts) {
		fmt.Fprintln(os.Stderr, w)
	}
	fontFiles, sysFb, err := resolveFontFiles(fonts, appBytes, mods)
	if err != nil {
		return nil, err
	}
	baseBin, err := resolveRuntimeBinary(target)
	if err != nil {
		return nil, err
	}
	binBytes, err := os.ReadFile(baseBin)
	if err != nil {
		return nil, err
	}

	if len(mods) == 0 && len(fontFiles) == 0 && !sysFb {
		var footer [16]byte
		binary.LittleEndian.PutUint64(footer[0:8], uint64(len(appBytes)))
		copy(footer[8:16], appFooterMagic)

		out := make([]byte, 0, len(binBytes)+len(appBytes)+16)
		out = append(out, binBytes...)
		out = append(out, appBytes...)
		out = append(out, footer[:]...)
		return out, nil
	}
	var modsBuf []byte
	var u32 [4]byte
	if len(mods) > 0 {
		binary.LittleEndian.PutUint32(u32[:], uint32(len(mods)))
		modsBuf = append(modsBuf, u32[:]...)
		for _, m := range mods {
			nb := []byte(m.name)
			binary.LittleEndian.PutUint32(u32[:], uint32(len(nb)))
			modsBuf = append(modsBuf, u32[:]...)
			modsBuf = append(modsBuf, nb...)
			binary.LittleEndian.PutUint32(u32[:], uint32(len(m.code)))
			modsBuf = append(modsBuf, u32[:]...)
			modsBuf = append(modsBuf, m.code...)
		}
	}
	if len(fontFiles) == 0 && !sysFb {
		var footer [24]byte
		binary.LittleEndian.PutUint64(footer[0:8], uint64(len(appBytes)))
		binary.LittleEndian.PutUint64(footer[8:16], uint64(len(modsBuf)))
		copy(footer[16:24], pkgFooterMagic)

		out := make([]byte, 0, len(binBytes)+len(appBytes)+len(modsBuf)+24)
		out = append(out, binBytes...)
		out = append(out, appBytes...)
		out = append(out, modsBuf...)
		out = append(out, footer[:]...)
		return out, nil
	}

	var fontsBuf []byte
	if len(fontFiles) > 0 {
		binary.LittleEndian.PutUint32(u32[:], uint32(len(fontFiles)))
		fontsBuf = append(fontsBuf, u32[:]...)
		for _, fp := range fontFiles {
			fb, err := os.ReadFile(fp)
			if err != nil {
				return nil, err
			}
			binary.LittleEndian.PutUint32(u32[:], uint32(len(fb)))
			fontsBuf = append(fontsBuf, u32[:]...)
			fontsBuf = append(fontsBuf, fb...)
		}
	}
	var flags uint32
	if sysFb {
		flags |= 1
	}
	var footer [36]byte
	binary.LittleEndian.PutUint32(footer[0:4], flags)
	binary.LittleEndian.PutUint64(footer[4:12], uint64(len(appBytes)))
	binary.LittleEndian.PutUint64(footer[12:20], uint64(len(modsBuf)))
	binary.LittleEndian.PutUint64(footer[20:28], uint64(len(fontsBuf)))
	copy(footer[28:36], pkg2FooterMagic)

	out := make([]byte, 0, len(binBytes)+len(appBytes)+len(modsBuf)+len(fontsBuf)+36)
	out = append(out, binBytes...)
	out = append(out, appBytes...)
	out = append(out, modsBuf...)
	out = append(out, fontsBuf...)
	out = append(out, footer[:]...)
	return out, nil
}

func dirMaxModTime(dir string) (time.Time, error) {
	var latest time.Time
	err := filepath.WalkDir(dir, func(path string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return nil
		}
		ext := strings.ToLower(filepath.Ext(path))
		if ext != ".html" && ext != ".css" && ext != ".js" && ext != ".jsx" && ext != ".mjs" {
			return nil
		}
		if info, err := d.Info(); err == nil && info.ModTime().After(latest) {
			latest = info.ModTime()
		}
		return nil
	})
	return latest, err
}

func cmdBuild(args []string) error {
	if len(args) < 1 {
		return fmt.Errorf("usage: banelit build <app.html> [--fonts <pack,...|auto|all>] [--target <os-arch>] [-o <out>]")
	}
	appPath := args[0]
	if _, err := os.Stat(appPath); err != nil && !filepath.IsAbs(appPath) {
		appPath = filepath.Join(repoRoot(), appPath)
	}
	outPath := "app-bin"
	cliFonts := ""
	target := ""
	for i := 1; i < len(args); i++ {
		if args[i] == "-o" && i+1 < len(args) {
			outPath = args[i+1]
			i++
		} else if args[i] == "--fonts" && i+1 < len(args) {
			cliFonts = args[i+1]
			i++
		} else if strings.HasPrefix(args[i], "--fonts=") {
			cliFonts = strings.TrimPrefix(args[i], "--fonts=")
		} else if args[i] == "--target" && i+1 < len(args) {
			target = args[i+1]
			i++
		} else if strings.HasPrefix(args[i], "--target=") {
			target = strings.TrimPrefix(args[i], "--target=")
		}
	}
	fonts, err := resolveFontsOption(appPath, cliFonts)
	if err != nil {
		return err
	}
	out, err := buildBundledBytes(appPath, fonts, target)
	if err != nil {
		return err
	}
	if err := os.WriteFile(outPath, out, 0o755); err != nil {
		return err
	}
	fmt.Printf("built %s (%d bytes, %.2f MB)\n", outPath, len(out), float64(len(out))/(1024*1024))
	return nil
}

func cmdPackage(args []string) error {
	if len(args) < 1 {
		return fmt.Errorf("usage: banelit-tool package <app.html> [--name Name] [--os darwin|linux|windows] [--fonts cjk] [-o dist]")
	}
	appPath := args[0]
	if _, err := os.Stat(appPath); err != nil && !filepath.IsAbs(appPath) {
		appPath = filepath.Join(repoRoot(), appPath)
	}
	name := "BaneLitApp"
	targetOS := runtime.GOOS
	format := ""
	outDir := "dist"
	cliFonts := ""
	target := ""
	for i := 1; i < len(args); i++ {
		switch args[i] {
		case "--name":
			if i+1 < len(args) {
				name = args[i+1]
				i++
			}
		case "--os":
			if i+1 < len(args) {
				targetOS = args[i+1]
				i++
			}
		case "--target":
			if i+1 < len(args) {
				target = args[i+1]
				i++
			}
		case "--format":
			if i+1 < len(args) {
				format = args[i+1]
				i++
			}
		case "--fonts":
			if i+1 < len(args) {
				cliFonts = args[i+1]
				i++
			}
		case "-o":
			if i+1 < len(args) {
				outDir = args[i+1]
				i++
			}
		default:
			if strings.HasPrefix(args[i], "--fonts=") {
				cliFonts = strings.TrimPrefix(args[i], "--fonts=")
			} else if strings.HasPrefix(args[i], "--target=") {
				target = strings.TrimPrefix(args[i], "--target=")
			}
		}
	}
	if target == "" {
		arch := runtime.GOARCH
		if targetOS == "windows" {
			arch = "amd64"
		}
		target = targetOS + "-" + arch
	}
	if osPart, _, ok := strings.Cut(target, "-"); ok {
		targetOS = osPart
	}
	fonts, err := resolveFontsOption(appPath, cliFonts)
	if err != nil {
		return err
	}
	bundled, err := buildBundledBytes(appPath, fonts, target)
	if err != nil {
		return err
	}
	var outPath string
	if format == "deb" {
		outPath, err = buildDEB(target, name, bundled, outDir)
	} else if format == "dmg" {
		appDir, berr := packageBundle("darwin", target, name, bundled, outDir)
		if berr != nil {
			return berr
		}
		outPath, err = buildDMG(appDir, target, name, outDir)
	} else {
		outPath, err = packageBundle(targetOS, target, name, bundled, outDir)
	}
	if err != nil {
		return err
	}
	fmt.Printf("packaged %s\n", outPath)
	return nil
}

func ensureNoOverwrite(path string) error {
	if _, err := os.Stat(path); err == nil {
		return fmt.Errorf("output already exists: %s (refusing to overwrite)", path)
	}
	return nil
}

func buildDMG(appDir, target, name, outDir string) (string, error) {
	dmgPath := filepath.Join(outDir, name+"-"+target+".dmg")
	if err := ensureNoOverwrite(dmgPath); err != nil {
		return "", err
	}
	if err := runCmd("hdiutil", "create", "-volname", name, "-srcfolder", appDir, "-format", "UDZO", dmgPath); err != nil {
		return "", err
	}
	return dmgPath, nil
}

func buildDEB(target, name string, binBytes []byte, outDir string) (string, error) {
	if err := os.MkdirAll(outDir, 0o755); err != nil {
		return "", err
	}
	debArch := "amd64"
	if _, a, ok := strings.Cut(target, "-"); ok && a != "" {
		debArch = a
	}
	pkg := strings.ToLower(strings.ReplaceAll(name, " ", "-"))
	debPath := filepath.Join(outDir, fmt.Sprintf("%s_1.0.0_%s.deb", pkg, debArch))
	if err := ensureNoOverwrite(debPath); err != nil {
		return "", err
	}

	var ctrlBuf bytes.Buffer
	cgw := gzip.NewWriter(&ctrlBuf)
	ctw := tar.NewWriter(cgw)
	control := fmt.Sprintf("Package: %s\nVersion: 1.0.0\nArchitecture: amd64\nMaintainer: BaneLit\nDescription: %s packaged with BaneLit\n", pkg, name)
	_ = ctw.WriteHeader(&tar.Header{Name: "./control", Mode: 0o644, Size: int64(len(control))})
	_, _ = ctw.Write([]byte(control))
	_ = ctw.Close()
	_ = cgw.Close()

	var dataBuf bytes.Buffer
	dgw := gzip.NewWriter(&dataBuf)
	dtw := tar.NewWriter(dgw)
	binDest := "./usr/local/bin/" + pkg
	_ = dtw.WriteHeader(&tar.Header{Name: binDest, Mode: 0o755, Size: int64(len(binBytes))})
	_, _ = dtw.Write(binBytes)
	iconDest := "./usr/share/icons/hicolor/512x512/apps/" + pkg + ".png"
	_ = dtw.WriteHeader(&tar.Header{Name: iconDest, Mode: 0o644, Size: int64(len(appIconPNG))})
	_, _ = dtw.Write(appIconPNG)
	desktop := fmt.Sprintf("[Desktop Entry]\nType=Application\nName=%s\nExec=%s\nIcon=%s\n", name, pkg, pkg)
	_ = dtw.WriteHeader(&tar.Header{Name: "./usr/share/applications/" + pkg + ".desktop", Mode: 0o644, Size: int64(len(desktop))})
	_, _ = dtw.Write([]byte(desktop))
	_ = dtw.Close()
	_ = dgw.Close()

	var arBuf bytes.Buffer
	arBuf.WriteString("!<arch>\n")
	writeArMember(&arBuf, "debian-binary", []byte("2.0\n"))
	writeArMember(&arBuf, "control.tar.gz", ctrlBuf.Bytes())
	writeArMember(&arBuf, "data.tar.gz", dataBuf.Bytes())
	if err := os.WriteFile(debPath, arBuf.Bytes(), 0o644); err != nil {
		return "", err
	}
	return debPath, nil
}

func writeArMember(buf *bytes.Buffer, name string, data []byte) {
	hdr := fmt.Sprintf("%-16s%-12d%-6d%-6d%-8o%-10d`\n", name, 0, 0, 0, 0o100644, len(data))
	buf.WriteString(hdr)
	buf.Write(data)
	if len(data)%2 == 1 {
		buf.WriteByte('\n')
	}
}

func packageBundle(targetOS, target, name string, binBytes []byte, outDir string) (string, error) {
	if err := os.MkdirAll(outDir, 0o755); err != nil {
		return "", err
	}
	switch targetOS {
	case "darwin":
		appDir := filepath.Join(outDir, name+"-"+target+".app")
		if err := ensureNoOverwrite(appDir); err != nil {
			return "", err
		}
		macosDir := filepath.Join(appDir, "Contents", "MacOS")
		resDir := filepath.Join(appDir, "Contents", "Resources")
		if err := os.MkdirAll(macosDir, 0o755); err != nil {
			return "", err
		}
		if err := os.MkdirAll(resDir, 0o755); err != nil {
			return "", err
		}
		if err := os.WriteFile(filepath.Join(macosDir, name), binBytes, 0o755); err != nil {
			return "", err
		}
		if err := os.WriteFile(filepath.Join(resDir, "icon.icns"), buildICNS(appIconPNG), 0o644); err != nil {
			return "", err
		}
		plist := fmt.Sprintf(`<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleExecutable</key><string>%s</string>
  <key>CFBundleIdentifier</key><string>dev.banelit.%s</string>
  <key>CFBundleName</key><string>%s</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
`, name, name, name)
		if err := os.WriteFile(filepath.Join(appDir, "Contents", "Info.plist"), []byte(plist), 0o644); err != nil {
			return "", err
		}
		return appDir, nil
	case "linux":
		tarPath := filepath.Join(outDir, name+"-"+target+".tar.gz")
		if err := ensureNoOverwrite(tarPath); err != nil {
			return "", err
		}
		f, err := os.Create(tarPath)
		if err != nil {
			return "", err
		}
		defer f.Close()
		gw := gzip.NewWriter(f)
		defer gw.Close()
		tw := tar.NewWriter(gw)
		defer tw.Close()
		if err := tw.WriteHeader(&tar.Header{Name: name + "/" + name, Mode: 0o755, Size: int64(len(binBytes))}); err != nil {
			return "", err
		}
		if _, err := tw.Write(binBytes); err != nil {
			return "", err
		}
		if err := tw.WriteHeader(&tar.Header{Name: name + "/icon.png", Mode: 0o644, Size: int64(len(appIconPNG))}); err != nil {
			return "", err
		}
		if _, err := tw.Write(appIconPNG); err != nil {
			return "", err
		}
		desktop := fmt.Sprintf("[Desktop Entry]\nType=Application\nName=%s\nExec=%s\nIcon=icon.png\n", name, name)
		if err := tw.WriteHeader(&tar.Header{Name: name + "/" + name + ".desktop", Mode: 0o644, Size: int64(len(desktop))}); err != nil {
			return "", err
		}
		_, err = tw.Write([]byte(desktop))
		return tarPath, err
	case "windows":
		zipPath := filepath.Join(outDir, name+"-"+target+".zip")
		if err := ensureNoOverwrite(zipPath); err != nil {
			return "", err
		}
		f, err := os.Create(zipPath)
		if err != nil {
			return "", err
		}
		defer f.Close()
		zw := zip.NewWriter(f)
		defer zw.Close()
		w, err := zw.Create(name + ".exe")
		if err != nil {
			return "", err
		}
		if _, err := w.Write(binBytes); err != nil {
			return "", err
		}
		iw, err := zw.Create("icon.ico")
		if err != nil {
			return "", err
		}
		_, err = iw.Write(buildICO(appIconPNG))
		return zipPath, err
	default:
		return "", fmt.Errorf("unsupported os: %s", targetOS)
	}
}

func buildICNS(png []byte) []byte {
	chunkLen := uint32(8 + len(png))
	totalLen := uint32(8) + chunkLen
	buf := make([]byte, totalLen)
	copy(buf[0:4], "icns")
	binary.BigEndian.PutUint32(buf[4:8], totalLen)
	copy(buf[8:12], "ic09")
	binary.BigEndian.PutUint32(buf[12:16], chunkLen)
	copy(buf[16:], png)
	return buf
}

func buildICO(png []byte) []byte {
	buf := make([]byte, 22+len(png))
	binary.LittleEndian.PutUint16(buf[0:2], 0)
	binary.LittleEndian.PutUint16(buf[2:4], 1)
	binary.LittleEndian.PutUint16(buf[4:6], 1)
	buf[6] = 0
	buf[7] = 0
	buf[8] = 0
	buf[9] = 0
	binary.LittleEndian.PutUint16(buf[10:12], 1)
	binary.LittleEndian.PutUint16(buf[12:14], 32)
	binary.LittleEndian.PutUint32(buf[14:18], uint32(len(png)))
	binary.LittleEndian.PutUint32(buf[18:22], 22)
	copy(buf[22:], png)
	return buf
}

func cmdSize(args []string) error {
	target := filepath.Join(repoRoot(), "target", "release", "banelit")
	if len(args) > 0 {
		target = args[0]
	} else {
		if err := runCmd("cargo", "build", "--release", "-p", "banelit-cli"); err != nil {
			return err
		}
	}
	info, err := os.Stat(target)
	if err != nil {
		return err
	}
	mb := float64(info.Size()) / (1024 * 1024)
	fmt.Printf("%s: %d bytes (%.2f MB) [target < 5.00 MB]\n", target, info.Size(), mb)
	return nil
}

func cmdBench(args []string) error {
	if err := runCmd("cargo", "build", "--release", "-p", "banelit-cli"); err != nil {
		return err
	}
	bin := filepath.Join(repoRoot(), "target", "release", "banelit")
	tmpHtml := filepath.Join(os.TempDir(), "banelit_bench_hello.html")
	_ = os.WriteFile(tmpHtml, []byte("<!DOCTYPE html><html><body><div>Hello</div></body></html>"), 0o644)
	defer os.Remove(tmpHtml)

	start := time.Now()
	if err := exec.Command(bin, "run", tmpHtml, "--headless").Run(); err != nil {
		return err
	}
	cold := time.Since(start)
	fmt.Printf("cold-start (headless): %v [target < 100ms]\n", cold)

	if err := runCmd(bin, "bench-rows", "10000"); err != nil {
		return err
	}
	return nil
}

func cmdCheck() error {
	if err := runCmd("cargo", "fmt", "--check"); err != nil {
		return err
	}
	return runCmd("cargo", "clippy", "--", "-D", "warnings")
}

func cmdTest() error {
	if err := runCmd("cargo", "test"); err != nil {
		return err
	}
	cmd := exec.Command("go", "test", "./...")
	cmd.Dir = filepath.Join(repoRoot(), "tools")
	cmd.Stdout = os.Stdout
	cmd.Stderr = os.Stderr
	return cmd.Run()
}
