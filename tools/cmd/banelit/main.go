package main

import (
	"archive/tar"
	"archive/zip"
	"compress/gzip"
	"embed"
	"encoding/binary"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
	"time"
)

const appFooterMagic = "BANELIT!"
const pkgFooterMagic = "BLPKG01!"

//go:embed all:templates/preact
var preactTemplateFS embed.FS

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

func cmdDev(args []string) error {
	if len(args) < 1 {
		return fmt.Errorf("usage: banelit-tool dev <app.html>")
	}
	appPath := args[0]
	if _, err := os.Stat(appPath); err != nil && !filepath.IsAbs(appPath) {
		appPath = filepath.Join(repoRoot(), appPath)
	}
	for {
		info, err := os.Stat(appPath)
		if err != nil {
			return err
		}
		lastMod := info.ModTime()
		cmd := exec.Command("cargo", "run", "-p", "banelit-cli", "--", "run", appPath)
		cmd.Dir = repoRoot()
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
				if cur, err := os.Stat(appPath); err == nil && cur.ModTime().After(lastMod) {
					_ = cmd.Process.Kill()
					<-done
					reloaded = true
				}
			}
		}
	}
}

func cmdBuild(args []string) error {
	if len(args) < 1 {
		return fmt.Errorf("usage: banelit-tool build <app.html> [-o <out>]")
	}
	appPath := args[0]
	if _, err := os.Stat(appPath); err != nil && !filepath.IsAbs(appPath) {
		appPath = filepath.Join(repoRoot(), appPath)
	}
	outPath := "app-bin"
	for i := 1; i < len(args); i++ {
		if args[i] == "-o" && i+1 < len(args) {
			outPath = args[i+1]
			i++
		}
	}
	if err := runCmd("cargo", "build", "--release", "-p", "banelit-cli"); err != nil {
		return err
	}
	baseBin := filepath.Join(repoRoot(), "target", "release", "banelit")
	binBytes, err := os.ReadFile(baseBin)
	if err != nil {
		return err
	}
	appBytes, err := os.ReadFile(appPath)
	if err != nil {
		return err
	}

	type modEntry struct {
		name string
		code []byte
	}
	var mods []modEntry
	appDir := filepath.Dir(appPath)
	_ = filepath.WalkDir(appDir, func(p string, d fs.DirEntry, werr error) error {
		if werr != nil || d.IsDir() {
			return nil
		}
		ext := strings.ToLower(filepath.Ext(p))
		if ext != ".js" && ext != ".mjs" {
			return nil
		}
		rel, rerr := filepath.Rel(appDir, p)
		if rerr != nil {
			return nil
		}
		data, rerr := os.ReadFile(p)
		if rerr == nil {
			mods = append(mods, modEntry{name: filepath.ToSlash(rel), code: data})
		}
		return nil
	})
	sort.Slice(mods, func(i, j int) bool { return mods[i].name < mods[j].name })

	var out []byte
	if len(mods) == 0 {
		var footer [16]byte
		binary.LittleEndian.PutUint64(footer[0:8], uint64(len(appBytes)))
		copy(footer[8:16], appFooterMagic)

		out = make([]byte, 0, len(binBytes)+len(appBytes)+16)
		out = append(out, binBytes...)
		out = append(out, appBytes...)
		out = append(out, footer[:]...)
	} else {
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

		out = make([]byte, 0, len(binBytes)+len(appBytes)+len(modsBuf)+24)
		out = append(out, binBytes...)
		out = append(out, appBytes...)
		out = append(out, modsBuf...)
		out = append(out, footer[:]...)
	}
	if err := os.WriteFile(outPath, out, 0o755); err != nil {
		return err
	}
	fmt.Printf("built %s (%d bytes, %.2f MB)\n", outPath, len(out), float64(len(out))/(1024*1024))
	return nil
}

func cmdPackage(args []string) error {
	if len(args) < 1 {
		return fmt.Errorf("usage: banelit-tool package <app.html> [--name Name] [--os darwin|linux|windows] [-o dist]")
	}
	appPath := args[0]
	if _, err := os.Stat(appPath); err != nil && !filepath.IsAbs(appPath) {
		appPath = filepath.Join(repoRoot(), appPath)
	}
	name := "BaneLitApp"
	targetOS := runtime.GOOS
	outDir := "dist"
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
		case "-o":
			if i+1 < len(args) {
				outDir = args[i+1]
				i++
			}
		}
	}
	if err := runCmd("cargo", "build", "--release", "-p", "banelit-cli"); err != nil {
		return err
	}
	baseBin := filepath.Join(repoRoot(), "target", "release", "banelit")
	binBytes, err := os.ReadFile(baseBin)
	if err != nil {
		return err
	}
	appBytes, err := os.ReadFile(appPath)
	if err != nil {
		return err
	}
	var footer [16]byte
	binary.LittleEndian.PutUint64(footer[0:8], uint64(len(appBytes)))
	copy(footer[8:16], appFooterMagic)
	bundled := append(append(binBytes, appBytes...), footer[:]...)
	outPath, err := packageBundle(targetOS, name, bundled, outDir)
	if err != nil {
		return err
	}
	fmt.Printf("packaged %s\n", outPath)
	return nil
}

func packageBundle(targetOS, name string, binBytes []byte, outDir string) (string, error) {
	if err := os.MkdirAll(outDir, 0o755); err != nil {
		return "", err
	}
	switch targetOS {
	case "darwin":
		appDir := filepath.Join(outDir, name+".app")
		macosDir := filepath.Join(appDir, "Contents", "MacOS")
		if err := os.MkdirAll(macosDir, 0o755); err != nil {
			return "", err
		}
		if err := os.WriteFile(filepath.Join(macosDir, name), binBytes, 0o755); err != nil {
			return "", err
		}
		plist := fmt.Sprintf(`<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleExecutable</key><string>%s</string>
  <key>CFBundleIdentifier</key><string>dev.banelit.%s</string>
  <key>CFBundleName</key><string>%s</string>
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
		desktop := fmt.Sprintf("[Desktop Entry]\nType=Application\nName=%s\nExec=%s\n", name, name)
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
		_, err = w.Write(binBytes)
		return zipPath, err
	default:
		return "", fmt.Errorf("unsupported os: %s", targetOS)
	}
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
