package main

import (
	"encoding/binary"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"time"
)

const appFooterMagic = "BANELIT!"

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
	fmt.Fprintln(os.Stderr, "usage: banelit-tool <new|dev|build|bench|size|check|test> [args]")
	os.Exit(2)
}

func cmdNew(args []string) error {
	if len(args) < 1 {
		return fmt.Errorf("usage: banelit-tool new <dir>")
	}
	dir := args[0]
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
	var footer [16]byte
	binary.LittleEndian.PutUint64(footer[0:8], uint64(len(appBytes)))
	copy(footer[8:16], appFooterMagic)

	out := make([]byte, 0, len(binBytes)+len(appBytes)+16)
	out = append(out, binBytes...)
	out = append(out, appBytes...)
	out = append(out, footer[:]...)
	if err := os.WriteFile(outPath, out, 0o755); err != nil {
		return err
	}
	fmt.Printf("built %s (%d bytes, %.2f MB)\n", outPath, len(out), float64(len(out))/(1024*1024))
	return nil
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
