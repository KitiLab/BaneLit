package main

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
)

type moduleEntry struct {
	name string
	code []byte
}

var scriptTagRe = regexp.MustCompile(`(?is)<script\b([^>]*)>`)
var attrRe = regexp.MustCompile(`(?is)([a-zA-Z_:][-a-zA-Z0-9_:.]*)\s*=\s*"([^"]*)"`)
var importmapBodyRe = regexp.MustCompile(`(?is)<script\b[^>]*type\s*=\s*"importmap"[^>]*>(.*?)</script\s*>`)
var inlineModuleRe = regexp.MustCompile(`(?is)<script\b([^>]*)>(.*?)</script\s*>`)

// moduleScriptSrcs returns the `src` values of `<script type="module">` tags.
func moduleScriptSrcs(html string) ([]string, []string) {
	var srcs []string
	var inline []string
	for _, m := range inlineModuleRe.FindAllStringSubmatch(html, -1) {
		attrs := map[string]string{}
		for _, a := range attrRe.FindAllStringSubmatch(m[1], -1) {
			attrs[strings.ToLower(a[1])] = a[2]
		}
		if !strings.EqualFold(attrs["type"], "module") {
			continue
		}
		if attrs["src"] != "" {
			srcs = append(srcs, attrs["src"])
		} else if strings.TrimSpace(m[2]) != "" {
			inline = append(inline, m[2])
		}
	}
	return srcs, inline
}

// importmapEntries parses the `imports` map of every `<script type="importmap">`.
func importmapEntries(html string) map[string]string {
	entries := map[string]string{}
	for _, m := range importmapBodyRe.FindAllStringSubmatch(html, -1) {
		parsed, err := parseImportmapImports([]byte(m[1]))
		if err != nil {
			continue
		}
		for k, v := range parsed {
			entries[k] = v
		}
	}
	return entries
}

// cleanModulePath normalizes a relative module path, like the runtime loader does.
func cleanModulePath(base, name string) string {
	if !strings.HasPrefix(name, "./") && !strings.HasPrefix(name, "../") {
		return strings.TrimPrefix(name, "/")
	}
	parts := []string{}
	if base != "" {
		dir := filepath.ToSlash(filepath.Dir(base))
		if dir != "." {
			parts = strings.Split(dir, "/")
		}
	}
	for _, seg := range strings.Split(name, "/") {
		switch seg {
		case "", ".":
		case "..":
			if len(parts) > 0 {
				parts = parts[:len(parts)-1]
			}
		default:
			parts = append(parts, seg)
		}
	}
	return strings.Join(parts, "/")
}

func isModuleExt(path string) bool {
	switch strings.ToLower(filepath.Ext(path)) {
	case ".js", ".mjs", ".jsx":
		return true
	}
	return false
}

// collectModules returns only the JavaScript modules reachable from the entry
// HTML module graph. Unreferenced files in the app directory are left out.
func collectModules(appPath string) ([]moduleEntry, error) {
	appDir := filepath.Dir(appPath)
	htmlBytes, err := os.ReadFile(appPath)
	if err != nil {
		return nil, err
	}
	html := string(htmlBytes)
	imports := importmapEntries(html)

	type pending struct {
		from string // module that imports this one, empty for the entry HTML
		spec string
	}
	var queue []pending
	srcs, inline := moduleScriptSrcs(html)
	for _, src := range srcs {
		queue = append(queue, pending{spec: src})
	}
	for _, body := range inline {
		for _, dep := range importSpecifiers(body) {
			if dep != "" && !strings.HasPrefix(dep, "http://") && !strings.HasPrefix(dep, "https://") {
				queue = append(queue, pending{spec: dep})
			}
		}
	}

	seen := map[string]bool{}
	var mods []moduleEntry
	for len(queue) > 0 {
		item := queue[0]
		queue = queue[1:]

		spec := item.spec
		if mapped, ok := imports[spec]; ok {
			spec = mapped
		}
		name := cleanModulePath(item.from, spec)
		path, ok := resolveModuleFile(appDir, name)
		if !ok {
			from := item.from
			if from == "" {
				from = filepath.Base(appPath)
			}
			return nil, fmt.Errorf("cannot bundle %q imported from %q: file not found", spec, from)
		}
		rel, err := filepath.Rel(appDir, path)
		if err != nil {
			return nil, err
		}
		name = filepath.ToSlash(rel)
		if seen[name] {
			continue
		}
		data, err := os.ReadFile(path)
		if err != nil {
			return nil, err
		}
		seen[name] = true
		if !isModuleExt(name) {
			continue
		}
		mods = append(mods, moduleEntry{name: name, code: data})
		for _, dep := range importSpecifiers(string(data)) {
			if dep == "" || strings.HasPrefix(dep, "http://") || strings.HasPrefix(dep, "https://") {
				continue
			}
			queue = append(queue, pending{from: name, spec: dep})
		}
	}
	sort.Slice(mods, func(i, j int) bool { return mods[i].name < mods[j].name })
	return mods, nil
}

// resolveModuleFile finds a module on disk, allowing extensionless imports.
func resolveModuleFile(appDir, name string) (string, bool) {
	candidates := []string{name}
	ext := strings.ToLower(filepath.Ext(name))
	if ext == "" {
		candidates = append(candidates, name+".js", name+".jsx", name+".mjs")
	}
	for _, c := range candidates {
		full := filepath.Join(appDir, filepath.FromSlash(c))
		rel, err := filepath.Rel(appDir, full)
		if err != nil || strings.HasPrefix(rel, "..") {
			return "", false
		}
		if info, err := os.Stat(full); err == nil && info.Mode().IsRegular() {
			resolved, err := filepath.EvalSymlinks(full)
			if err != nil {
				return "", false
			}
			appReal, err := filepath.EvalSymlinks(appDir)
			if err != nil {
				return "", false
			}
			if relReal, err := filepath.Rel(appReal, resolved); err != nil || strings.HasPrefix(relReal, "..") {
				return "", false
			}
			return full, true
		}
	}
	return "", false
}

// importSpecifiers lists module specifiers used by static and dynamic imports in src.
func importSpecifiers(src string) []string {
	var out []string
	i, n := 0, len(src)
	prevTok := ""
	for i < n {
		c := src[i]
		if c == '/' && i+1 < n && src[i+1] == '/' {
			for i < n && src[i] != '\n' {
				i++
			}
			continue
		}
		if c == '/' && i+1 < n && src[i+1] == '*' {
			i += 2
			for i+1 < n && !(src[i] == '*' && src[i+1] == '/') {
				i++
			}
			i = min(i+2, n)
			continue
		}
		if c == '\'' || c == '"' {
			lit, next, ok := readStringLiteral(src, i)
			if !ok {
				return out
			}
			if prevTok == "from" || prevTok == "import" || prevTok == "import(" {
				out = append(out, lit)
			}
			prevTok = "string"
			i = next
			continue
		}
		if c == '`' {
			next, ok := skipTemplateLiteral(src, i)
			if !ok {
				return out
			}
			prevTok = "string"
			i = next
			continue
		}
		if isIdentStart(c) {
			start := i
			for i < n && isIdentPart(src[i]) {
				i++
			}
			word := src[start:i]
			if word == "import" {
				j := skipSpace(src, i)
				if j < n && src[j] == '(' {
					j = skipSpace(src, j+1)
					if j < n && (src[j] == '\'' || src[j] == '"') {
						if lit, end, ok := readStringLiteral(src, j); ok {
							out = append(out, lit)
							i = end
							prevTok = "import("
							continue
						}
					}
					i = j
					prevTok = "import("
					continue
				}
				prevTok = "import"
				continue
			}
			prevTok = word
			continue
		}
		if !isSpace(c) {
			prevTok = string(c)
		}
		i++
	}
	return out
}

func parseImportmapImports(body []byte) (map[string]string, error) {
	var m struct {
		Imports map[string]string `json:"imports"`
	}
	if err := json.Unmarshal(body, &m); err != nil {
		return nil, err
	}
	return m.Imports, nil
}

func skipSpace(src string, i int) int {
	for i < len(src) && isSpace(src[i]) {
		i++
	}
	return i
}

func isSpace(c byte) bool {
	return c == ' ' || c == '\t' || c == '\n' || c == '\r'
}

func isIdentStart(c byte) bool {
	return c == '_' || c == '$' || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
}

func isIdentPart(c byte) bool {
	return isIdentStart(c) || (c >= '0' && c <= '9')
}

func readStringLiteral(src string, i int) (string, int, bool) {
	quote := src[i]
	i++
	start := i
	for i < len(src) {
		switch src[i] {
		case '\\':
			i += 2
			continue
		case quote:
			return src[start:i], i + 1, true
		}
		i++
	}
	return "", i, false
}

// skipTemplateLiteral skips a template literal, including `${...}` expressions.
func skipTemplateLiteral(src string, i int) (int, bool) {
	i++
	for i < len(src) {
		switch src[i] {
		case '\\':
			i += 2
		case '`':
			return i + 1, true
		case '$':
			if i+1 < len(src) && src[i+1] == '{' {
				i = skipBraces(src, i+2)
				continue
			}
			i++
		default:
			i++
		}
	}
	return i, false
}

// skipBraces skips a balanced `{...}` expression that starts after the brace.
func skipBraces(src string, i int) int {
	depth := 1
	for i < len(src) && depth > 0 {
		switch src[i] {
		case '{':
			depth++
			i++
		case '}':
			depth--
			i++
		case '\'', '"':
			if _, next, ok := readStringLiteral(src, i); ok {
				i = next
			} else {
				return len(src)
			}
		case '`':
			next, ok := skipTemplateLiteral(src, i)
			if !ok {
				return len(src)
			}
			i = next
		default:
			i++
		}
	}
	return i
}

// inlineLocalStylesheets replaces local <link rel="stylesheet" href="..."> tags with <style> blocks.
func inlineLocalStylesheets(appPath string, htmlBytes []byte) ([]byte, error) {
	appDir, err := filepath.EvalSymlinks(filepath.Dir(appPath))
	if err != nil {
		return nil, err
	}
	linkRe := regexp.MustCompile(`(?is)<link\b([^>]*)/?>`)
	attrRe := regexp.MustCompile(`(?is)\b(rel|href)\s*=\s*(?:"([^"]*)"|'([^']*)')`)
	src := string(htmlBytes)
	var out strings.Builder
	last := 0
	for _, m := range linkRe.FindAllStringSubmatchIndex(src, -1) {
		var relVal, href string
		for _, am := range attrRe.FindAllStringSubmatch(src[m[2]:m[3]], -1) {
			v := am[2]
			if v == "" {
				v = am[3]
			}
			if strings.EqualFold(am[1], "rel") {
				relVal = v
			} else if strings.EqualFold(am[1], "href") {
				href = v
			}
		}
		if !strings.EqualFold(relVal, "stylesheet") || href == "" {
			continue
		}
		if strings.HasPrefix(href, "http://") || strings.HasPrefix(href, "https://") {
			return nil, fmt.Errorf("unsupported remote stylesheet %q", href)
		}
		rel := strings.TrimPrefix(href, "./")
		cand := filepath.Join(appDir, filepath.FromSlash(rel))
		resolved, err := filepath.EvalSymlinks(cand)
		if err != nil {
			return nil, fmt.Errorf("stylesheet %q missing", href)
		}
		if relReal, err := filepath.Rel(appDir, resolved); err != nil || strings.HasPrefix(relReal, "..") {
			return nil, fmt.Errorf("stylesheet %q escapes app directory", href)
		}
		cssBytes, err := os.ReadFile(resolved)
		if err != nil {
			return nil, err
		}
		out.WriteString(src[last:m[0]])
		out.WriteString("<style>\n")
		out.Write(cssBytes)
		out.WriteString("\n</style>")
		last = m[1]
	}
	if last == 0 {
		return htmlBytes, nil
	}
	out.WriteString(src[last:])
	return []byte(out.String()), nil
}
