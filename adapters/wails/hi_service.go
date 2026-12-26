// Package main —— Wails 3.x 原生适配器：统一宿主契约 host.run/compile/version
// 通过 os/exec 调真实 hi/hic 二进制（L2 原生桥接）。
package main

import (
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
)

// RunResult 对应宿主契约 host.run 的返回
type RunResult struct {
	Stdout   string `json:"stdout"`
	Stderr   string `json:"stderr"`
	ExitCode int    `json:"exitCode"`
}

// CompileResult 对应 host.compile
type CompileResult struct {
	OK          bool   `json:"ok"`
	Artifact    string `json:"artifact"`
	Diagnostics string `json:"diagnostics"`
}

// VersionResult 对应 host.version
type VersionResult struct {
	Hi     string `json:"hi"`
	Hic    string `json:"hic"`
	Stdlib string `json:"stdlib"`
}

// HiService 暴露给前端的绑定服务
type HiService struct {
	binDir string // 捆绑的 hi/hic 二进制目录
	stdlib string // 捆绑的 stdlib 目录
	tmpDir string // 临时源码目录
}

// NewHiService 从可执行文件所在目录推导资源路径（L3 分发：二进制+stdlib 随包捆绑）
func NewHiService() *HiService {
	exe, _ := os.Executable()
	base := filepath.Dir(exe)
	s := &HiService{
		binDir: filepath.Join(base, "bin"),
		stdlib: filepath.Join(base, "stdlib"),
		tmpDir: os.TempDir(),
	}
	return s
}

func (h *HiService) bin(names ...string) string {
	suffix := ""
	if runtime.GOOS == "windows" {
		suffix = ".exe"
	}
	for _, n := range names {
		p := filepath.Join(h.binDir, n+suffix)
		if _, err := os.Stat(p); err == nil {
			return p
		}
	}
	// 都没命中就返回首选名，交给 exec 报错（信息更直接）
	return filepath.Join(h.binDir, names[len(names)-1]+suffix)
}

// hiBin / hicBin 兼容两种发布命名：打包时改名 hi，仓库内是 hi_v0.1.6
func (h *HiService) hiBin() string  { return h.bin("hi", "hi_v0.1.6") }
func (h *HiService) hicBin() string { return h.bin("hic", "hic_v7.2") }

func (h *HiService) writeSource(code string) (string, error) {
	p := filepath.Join(h.tmpDir, "hi_run.hi")
	err := os.WriteFile(p, []byte(code), 0644)
	return p, err
}

// Run 执行 Hi 源码
func (h *HiService) Run(code string) (RunResult, error) {
	src, err := h.writeSource(code)
	if err != nil {
		return RunResult{}, err
	}
	cmd := exec.Command(h.hiBin(), "run", src)
	cmd.Env = append(os.Environ(), "HI_STDLIB="+h.stdlib)
	out, err := cmd.CombinedOutput()
	exit := 0
	if ee, ok := err.(*exec.ExitError); ok {
		exit = ee.ExitCode()
	}
	return RunResult{Stdout: string(out), Stderr: "", ExitCode: exit}, nil
}

// Compile 检查 Hi 源码
func (h *HiService) Compile(code string) (CompileResult, error) {
	src, err := h.writeSource(code)
	if err != nil {
		return CompileResult{}, err
	}
	cmd := exec.Command(h.hiBin(), "check", src)
	cmd.Env = append(os.Environ(), "HI_STDLIB="+h.stdlib)
	out, err := cmd.CombinedOutput()
	return CompileResult{OK: err == nil, Artifact: "", Diagnostics: string(out)}, nil
}

// Version 查询编译器版本
func (h *HiService) Version() (VersionResult, error) {
	out := h.versionOf(h.hiBin())
	return VersionResult{
		Hi:     out,
		Hic:    h.versionOf(h.hicBin()),
		Stdlib: filepath.Base(h.stdlib),
	}, nil
}

// versionOf 调二进制 --version，失败时返回空串而不是让整个调用报错
func (h *HiService) versionOf(exe string) string {
	out, err := exec.Command(exe, "--version").Output()
	if err != nil {
		return ""
	}
	return strings.TrimSpace(string(out))
}
