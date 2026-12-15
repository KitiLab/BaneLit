package main

import (
	"archive/tar"
	"archive/zip"
	"bytes"
	"compress/gzip"
	"embed"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"io/fs"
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
		err = cmdCheck()
	case "test":
		err = cmdTest()
	default:
		usage()
	}
	if err != nil {
		fmt.Fprintf(os.Stderr, "error: %v\n", err)
		os.Exit(1)
	}
}

func usage() {
	fmt.Fprintln(os.Stderr, "usage: banelit-tool <new|dev|build|package|bench|size|check|test> [args]")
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

func cmdDev(args []string) error {
	if len(args) < 1 {
		return fmt.Errorf("usage: banelit-tool dev <app.html> [--fonts cjk]")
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
	features := cargoFeaturesForFonts(fonts, rawHTML, mods)
	appDir := filepath.Dir(appPath)
	for {
		lastMod, err := dirMaxModTime(appDir)
		if err != nil {
			return err
		}
		cargoArgs := []string{"run", "-p", "banelit-cli"}
		if features != "" {
			cargoArgs = append(cargoArgs, "--features", features)
		}
		cargoArgs = append(cargoArgs, "--", "run", appPath)
		cmd := exec.Command("cargo", cargoArgs...)
		cmd.Dir = repoRoot()
		cmd.Env = append(os.Environ(), "BANELIT_DEV=1")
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

func buildBundledBytes(appPath, fonts string) ([]byte, error) {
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
	cargoArgs := []string{"build", "--release", "-p", "banelit-cli"}
	if features := cargoFeaturesForFonts(fonts, appBytes, mods); features != "" {
		cargoArgs = append(cargoArgs, "--features", features)
	}
	if err := runCmd("cargo", cargoArgs...); err != nil {
		return nil, err
	}
	baseBin := filepath.Join(repoRoot(), "target", "release", "banelit")
	binBytes, err := os.ReadFile(baseBin)
	if err != nil {
		return nil, err
	}

	if len(mods) == 0 {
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
		return fmt.Errorf("usage: banelit-tool build <app.html> [--fonts cjk] [-o <out>]")
	}
	appPath := args[0]
	if _, err := os.Stat(appPath); err != nil && !filepath.IsAbs(appPath) {
		appPath = filepath.Join(repoRoot(), appPath)
	}
	outPath := "app-bin"
	cliFonts := ""
	for i := 1; i < len(args); i++ {
		if args[i] == "-o" && i+1 < len(args) {
			outPath = args[i+1]
			i++
		} else if args[i] == "--fonts" && i+1 < len(args) {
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
	out, err := buildBundledBytes(appPath, fonts)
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
			}
		}
	}
	fonts, err := resolveFontsOption(appPath, cliFonts)
	if err != nil {
		return err
	}
	bundled, err := buildBundledBytes(appPath, fonts)
	if err != nil {
		return err
	}
	var outPath string
	if format == "deb" {
		outPath, err = buildDEB(name, bundled, outDir)
	} else if format == "dmg" {
		appDir, berr := packageBundle("darwin", name, bundled, outDir)
		if berr != nil {
			return berr
		}
		outPath, err = buildDMG(appDir, name, outDir)
	} else {
		outPath, err = packageBundle(targetOS, name, bundled, outDir)
	}
	if err != nil {
		return err
	}
	fmt.Printf("packaged %s\n", outPath)
	return nil
}

func buildDMG(appDir, name, outDir string) (string, error) {
	dmgPath := filepath.Join(outDir, name+".dmg")
	if err := runCmd("hdiutil", "create", "-volname", name, "-srcfolder", appDir, "-ov", "-format", "UDZO", dmgPath); err != nil {
		return "", err
	}
	return dmgPath, nil
}

func buildDEB(name string, binBytes []byte, outDir string) (string, error) {
	if err := os.MkdirAll(outDir, 0o755); err != nil {
		return "", err
	}
	pkg := strings.ToLower(strings.ReplaceAll(name, " ", "-"))
	debPath := filepath.Join(outDir, pkg+"_1.0.0_amd64.deb")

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

func packageBundle(targetOS, name string, binBytes []byte, outDir string) (string, error) {
	if err := os.MkdirAll(outDir, 0o755); err != nil {
		return "", err
	}
	switch targetOS {
	case "darwin":
		appDir := filepath.Join(outDir, name+".app")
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
		tarPath := filepath.Join(outDir, name+"-linux.tar.gz")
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
		zipPath := filepath.Join(outDir, name+"-windows.zip")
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
