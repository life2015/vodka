// Read-only status for a portable VODKA HDR install. File paths are relative
// to this executable. No hooks, background task, network or settings writes.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <dxgi1_6.h>
#include <cstdio>
#include <array>
#include <charconv>
#include <algorithm>
#include <filesystem>
#include <fstream>
#include <map>
#include <string>
#include <vector>

namespace fs = std::filesystem;
using std::string;

static void line(const string& text = "") {
    string s = text + "\r\n";
    HANDLE h = GetStdHandle(STD_OUTPUT_HANDLE);
    DWORD mode = 0, written = 0;
    if (GetConsoleMode(h, &mode)) {
        std::wstring w(s.size(), 0);
        int n = MultiByteToWideChar(CP_UTF8, 0, s.data(), int(s.size()), w.data(), int(w.size()));
        WriteConsoleW(h, w.data(), DWORD(n), &written, nullptr);
    } else {
        WriteFile(h, s.data(), DWORD(s.size()), &written, nullptr);
    }
}

static string value(const string& s, const string& key) {
    auto start = s.find(key);
    if (start == string::npos) return {};
    start += key.size();
    return s.substr(start, s.find_first_of("\t \r\n,", start) - start);
}
static bool has(const string& s, const char* piece) { return s.find(piece) != string::npos; }

struct PresentCounts {
    unsigned samples = 0, front = 0, frontHdr = 0;
};

struct Log {
    bool play = false, simulated = false, hdr = false, checked = false;
    bool scene = false, pq = false, dlss = false, warp = false;
    bool perfError = false;
    string start, last, hud, latest, mode, warpCount;
    unsigned reports = 0, fg = 0, bg = 0;
    std::array<PresentCounts, 7> byFactor{};
    string input, output;
    bool dlaa = false, paused = false;
    string initialFocus;
    bool splitRequested = false, splitSeen = false, uiFallback = false;
    unsigned alpha3 = 0, recompose3 = 0;

    void parse(const string& s) {
        if (s.rfind("[launcher] Play ", 0) == 0 && has(s, "vodka.exe")) {
            *this = Log{};
            play = true;
        }
        if (!play) return;
        if (s.rfind("[stderr] 20", 0) == 0 && s.size() >= 28) {
            last = s.substr(9, 19);
            if (start.empty()) start = last;
        }
        if (has(s, "QA only: simulated OLED")) simulated = true;
        if (has(s, "falling back to SDR") || has(s, "presenting SDR")) {
            checked = true;
            hdr = false;
        }
        if (has(s, "swap chain: HDR10 (DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020) active")) {
            checked = hdr = true;
            hud = value(s, "paper_white=");
        }
        if (has(s, "HDR native draw") && has(s, "enabled=true")) {
            scene |= has(s, "pass=\"scene\"");
            pq |= has(s, "pass=\"PQ\"");
            string k = value(s, "mapper=");
            if (k == "5.0") mode = "RenoDX";
            else if (k == "6.0") mode = "PsychoV-22";
            else mode = "模式 " + k;
        }
        if (has(s, "display mode:") && has(s, "foreground=") && initialFocus.empty())
            initialFocus = value(s, "foreground=");
        if (has(s, "DLSS: first frame evaluated")) {
            input = value(s, "input=");
            output = value(s, "output=");
            dlaa = !input.empty() && input == output && value(s, "perf_quality=") == "5";
        }
        if (has(s, "DLSS frame generation: on")) dlss = true;
        if (has(s, "DLSS HUD: native plane reservation")) splitRequested = true;
        if (has(s, "DLSS HUD: current presentation planes") && value(s, "layout=")=="Paired") splitSeen = true;
        if (has(s,"DLSS HUD:") && (has(s,"retrying the same multiplier") ||
            has(s,"alpha allocation failed") || has(s,"UI mask unavailable"))) uiFallback = true;
        if (has(s, "DLSS frame generation: paused for frame")) paused = true;
        if (has(s, "DLSS frame generation: running") && has(s, "presented_each=")) {
            paused = false;
            ++reports;
            latest = value(s, "presented_each=");
            const auto focus = value(s, "fg_window=");
            if (focus == "front") ++fg;
            else if (focus == "back") ++bg;
            if (value(s, "status=") == "0x0" && latest.size() == 1 && latest[0] >= '1' && latest[0] <= '6') {
                auto& count = byFactor[latest[0] - '0'];
                ++count.samples;
                if (focus == "front") {
                    ++count.front;
                    if (value(s, "hdr10=") == "true") ++count.frontHdr;
                    // All observations refer to one engine report, never the
                    // union of a paused sample and a later foreground frame.
                    if (latest=="3" && value(s,"hud_layout=")=="Paired" &&
                        value(s,"hudless=")=="true" && value(s,"ui_alpha=")=="true") {
                        ++alpha3;
                        if (value(s,"ui_recomposition=")=="true") ++recompose3;
                    }
                }
            }
        }
        if (has(s, "frame warp (Reflex 2): telemetry")) {
            string n = value(s, "warped=");
            if (!n.empty() && n != "0" && value(s,"gpu_us=") != "0") {
                warp = true;
                warpCount = n;
            }
        }
        if (has(s, "HDR root budget exceeded") || has(s, "HDR replacements unavailable") ||
            has(s, "HDR pixel shader requires")) perfError = true;
    }
};

static string trim(string v) {
    auto b = v.find_first_not_of(" \r\n\t");
    return b == string::npos ? "" : v.substr(b, v.find_last_not_of(" \r\n\t") - b + 1);
}

static std::map<string,string> picture(const fs::path& dir) {
    std::map<string,string> values;
    std::ifstream f(dir / "data" / "7952987A" / "settings.ini");
    string x;
    bool on = false;
    while (std::getline(f,x)) {
        x = trim(x.substr(0, x.find_first_of(";#")));
        if (x.empty()) continue;
        if (x[0] == '[') { on = x == "[picture]"; continue; }
        auto eq = x.find('=');
        if (!on || eq == string::npos) continue;
        const string key = trim(x.substr(0,eq)), v = trim(x.substr(eq+1));
        if (v.size() < 40 && v.find_first_not_of("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789. -_") == string::npos)
            values[key] = v;
    }
    return values;
}

static void outputs() {
    IDXGIFactory1* factory = nullptr;
    if (FAILED(CreateDXGIFactory1(IID_PPV_ARGS(&factory)))) {
        line("  无法读取 DXGI 显示状态。");
        return;
    }
    int total = 0, hdr = 0;
    for (UINT a=0;;++a) {
        IDXGIAdapter1* adapter = nullptr;
        if (FAILED(factory->EnumAdapters1(a, &adapter))) break;
        for (UINT i=0;;++i) {
            IDXGIOutput* out = nullptr;
            if (FAILED(adapter->EnumOutputs(i,&out))) break;
            IDXGIOutput6* output = nullptr;
            if (SUCCEEDED(out->QueryInterface(IID_PPV_ARGS(&output)))) {
                DXGI_OUTPUT_DESC1 d{};
                if (SUCCEEDED(output->GetDesc1(&d)) && d.AttachedToDesktop) {
                    ++total;
                    bool pq = d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
                    hdr += pq;
                    DEVMODEW m{};
                    m.dmSize = sizeof(m);
                    EnumDisplaySettingsW(d.DeviceName, ENUM_CURRENT_SETTINGS, &m);
                    char buf[350]{};
                    std::snprintf(buf,sizeof(buf),"  %ls   %lu × %lu   %lu Hz   %u bit   %s",d.DeviceName,
                                  m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency, d.BitsPerColor, pq ? "HDR10 · PQ / BT.2020" : "未检测到 HDR10");
                    line(buf);
                    if (pq) {
                        std::snprintf(buf,sizeof(buf),"  系统报告的峰值 %.0f 尼特，满屏 %.0f 尼特。", d.MaxLuminance, d.MaxFullFrameLuminance);
                        line(buf);
                    }
                }
                output->Release();
            }
            out->Release();
        }
        adapter->Release();
    }
    factory->Release();
    if (!total) line("  没有查到活动显示器。");
    else if (!hdr) line("  当前会回退到 SDR。接好 C1 后，先为电视开启 Windows HDR，再启动游戏。");
    else if (total>1) line("  多屏时，请确认游戏实际显示在上方标有 HDR10 的屏幕。");
}

// Read scalar fields of the unlocker's flat status record. Missing, malformed
// or stale values cannot confirm XeMFG activity.
static string scalar(const string& data, const string& key) {
    const string token = "\"" + key + "\"";
    auto p = data.find(token);
    if (p == string::npos) return {};
    p = data.find_first_not_of(" \r\n\t", p + token.size());
    if (p == string::npos || data[p] != ':') return {};
    p = data.find_first_not_of(" \r\n\t", p + 1);
    if (p == string::npos) return {};
    if (data[p] == '"') {
        const auto end = data.find('"', p + 1);
        if (end == string::npos || end-p > 40) return {};
        return data.substr(p+1, end-p-1);
    }
    const auto end = data.find_first_of(" \r\n\t,}", p);
    if (end == string::npos || end-p > 30) return {};
    return data.substr(p, end-p);
}

static unsigned long long number(const string& v) {
    unsigned long long n = 0;
    const auto b = v.data(), e = b+v.size();
    auto parsed = std::from_chars(b, e, n);
    return parsed.ec == std::errc{} && parsed.ptr == e ? n : 0;
}

static bool sameLaunch(const string& birth, const string& start) {
    if (start.size() != 19) return false;
    ULARGE_INTEGER n{};
    n.QuadPart = number(birth);
    if (!n.QuadPart) return false;
    // The first timestamp can trail the actual process creation by a few seconds.
    SYSTEMTIME ref{};
    if (sscanf_s(start.c_str(),"%hu-%hu-%huT%hu:%hu:%hu",&ref.wYear,&ref.wMonth,&ref.wDay,
                 &ref.wHour,&ref.wMinute,&ref.wSecond) != 6) return false;
    FILETIME t{};
    if (!SystemTimeToFileTime(&ref,&t)) return false;
    ULARGE_INTEGER m{};
    m.LowPart = t.dwLowDateTime; m.HighPart = t.dwHighDateTime;
    return n.QuadPart < m.QuadPart + 10000000ULL && m.QuadPart <= n.QuadPart + 100000000ULL;
}

struct XeStatus {
    string factor;
    bool standalone = false, generating = false;
    bool dlss3 = false, alpha = false, composition = false;
    double base = 0, fps = 0;
    void parse(const string& json, const string& start) {
        *this = XeStatus{};
        if (json.empty() || json.size() > 131072 || json.find_last_not_of(" \n\t\r") == string::npos ||
            json[json.find_last_not_of(" \n\t\r")] != '}' || !sameLaunch(scalar(json, "processBirth"), start)) return;
        standalone = scalar(json, "xemfgStandalone") == "true";
        if (!standalone) {
            dlss3 = scalar(json,"xemfgStandalone")=="false" &&
                scalar(json,"activeFrameGeneration")=="dlss" &&
                scalar(json,"appliedFrameGenerationOn")=="true" &&
                scalar(json,"dlssgStatus")=="0" && scalar(json,"actualFramesPresented")=="3";
            if (!dlss3) return;
            alpha = scalar(json,"hudlessTagActive")=="true" && scalar(json,"uiAlphaTagActive")=="true";
            composition = alpha && scalar(json,"gameUiRecompositionEnabled")=="true";
            const auto ms = scalar(json,"fpsSampleAgeMs");
            if ((ms=="0" || number(ms)>0) && number(ms)<3000) {
                base = double(number(scalar(json,"realFpsMilli")))/1000.0;
                fps = double(number(scalar(json,"dlssFpsMilli")))/1000.0;
            }
            return;
        }
        factor = scalar(json, "xemfgFrames");
        generating = scalar(json,"xemfgGenerating")=="true" && scalar(json,"xemfgState")=="active" &&
                     scalar(json,"xemfgSource")=="dlssg" && scalar(json,"xemfgGameFg")=="true" &&
                     number(factor)>=2 && number(factor)<=6 &&
                     scalar(json,"actualFramesPresented")==factor;
        const auto age = scalar(json, "xemfgFpsAgeMs");
        if (generating && !age.empty() && (age=="0" || number(age)>0) && number(age) < 3000) {
            base = double(number(scalar(json,"xemfgBaseFpsMilli")))/1000.0;
            fps = double(number(scalar(json,"xemfgOutputFpsMilli")))/1000.0;
        }
    }
};

struct Captions {
    bool db=false, live=false, preview=false, lab=false;
    unsigned filtered=0;
    string policy;
    void parse(const string& x) {
        if (has(x,"Anchors (game_base")) *this = Captions{};
        if (has(x,"DB Ready")) db=true;
        if (has(x,"[M3_POLICY]")) policy=value(x,"captions=");
        if (has(x,"[M3_FILTER]") && has(x,"W=0 ") && has(x,"reason=wanted_only")) ++filtered;
        if (has(x,"QA only: display capability simulated")) lab=true;
        if (has(x,"[M3_DRAW]") && has(x,"caption=true")) {
            preview |= has(x,"preview=true");
            live |= has(x,"preview=false");
        }
    }
};

static void subtitle(const fs::path& dir, const Log& log) {
    string x, hdr, init;
    std::ifstream hook(dir / "mods" / "ViceHook.log");
    while (std::getline(hook,x)) {
        if (has(x,"ViceHook ") && has(x,"(release")) { hdr.clear(); init.clear(); }
        if (has(x,"Inline DirectComposition ready")) {
            init = "已初始化";
            hdr = has(x,"hdr=true") ? "HDR" : has(x,"hdr=false") ? "SDR" : "未知";
        }
    }
    Captions captions;
    std::ifstream probe(dir / "mods" / "LeonidaSub.probe.log");
    while (std::getline(probe,x)) captions.parse(x);
    if (init.empty()) line("  暂未看到 LeonidaSub 初始化记录。");
    else {
        line("  LeonidaSub  " + hdr + (captions.db ? "  ·  字幕库已加载" : "  ·  等待字幕库"));
        if (log.hdr && hdr=="SDR") line("  游戏和字幕层的 HDR 状态不同。请核对电视在 Windows 中的 HDR 开关，重启游戏。");
        if (captions.lab) line("  此次字幕层使用了模拟的显示能力。");
        if (!captions.policy.empty()) {
            string setting = captions.policy=="WantedOnly" ? "仅通缉时显示" : captions.policy=="Off" ? "关闭" : "全部显示";
            line("  警频字幕  " + setting + "  ·  已过滤无通缉时的通报 " + std::to_string(captions.filtered) + " 条");
        }
        if (captions.live) line("  已记录到游戏内警频字幕绘制。");
        if (captions.preview) line("  布局预览已绘制，单独计入测试。");
        if (!captions.live && !captions.filtered && captions.policy!="Off") line("  暂无符合当前条件的警频字幕。");
    }
}

int wmain() {
    std::vector<wchar_t> path(32768);
    const DWORD len = GetModuleFileNameW(nullptr, path.data(), DWORD(path.size()));
    if (!len || len >= path.size()) return 1;
    const auto dir = fs::path(path.data()).parent_path();
    line("VODKA 0.7.7  /  HDR 检查     LG C1");
    line();
    line("当前显示输出");
    outputs();
    line();
    line("保存的配置");
    const auto p = picture(dir);
    const auto get = [&](string k) { auto it = p.find(k); return it == p.end() ? string("默认") : it->second; };
    const string m = get("hdr_tonemap");
    line("  HDR " + get("hdr") + "  ·  " + (m == "renodx" ? "RenoDX" : m == "psychov-22" ? "PsychoV-22" : m)
        + "  ·  峰值 " + get("hdr_peak_brightness") + "  ·  场景白 " + get("hdr_game_nits") + "  ·  界面白 " + get("hdr_paper_white") + " 尼特");
    const bool native = get("upscaler")=="dlss" && get("upscaler_mode")=="native";
    line("  " + (native ? string("DLAA 原生") : get("upscaler")+" "+get("upscaler_mode"))
        + "  ·  渲染上限 " + get("frame_rate") + " fps  ·  Frame Warp " + get("frame_warp"));
    line("  游戏内帧生成设置  " + get("frame_generator") + " " + get("frame_generation")
        + "  ·  外部插帧的实际倍率请看下方记录");
    line();
    line("最近一次启动记录");
    std::ifstream file(dir / "logs" / "launcher.log");
    Log log;
    string x;
    while (std::getline(file,x)) log.parse(x);
    if (!log.play) {
        line("  暂无游戏日志。请从这一版启动器进入游戏。");
    } else {
        if (!log.start.empty()) line("  开始 " + log.start + " UTC");
        if (log.simulated) line("  这是模拟显示能力的诊断记录，不代表电视已接收 HDR。");
        line(log.hdr ? "  游戏已提交 HDR10 / BT.2020 PQ，启动时界面白 " + log.hud + " 尼特。"
             : log.checked ? "  游戏回退到了 SDR。" : "  暂无已确认的 HDR10 输出。");
        if (log.hdr) {
            if (log.scene && log.pq) line("  检测到场景和 PQ 两个处理阶段。最近一次启用的映射为 " + log.mode + "。");
            else if (log.scene) line("  场景调色已启用，等待 PQ 输出采样。");
            else line("  尚未记录到额外的场景调色，可能处于菜单或已关闭映射。");
            if (log.perfError) line("  发现 HDR 着色器回退，请检查 launcher.log。");
        }
        if (!log.input.empty())
            line("  最近渲染分辨率  " + log.input + " → " + log.output + (log.dlaa ? "  ·  DLAA 已生效" : ""));
        XeStatus xe;
        std::ifstream status(dir / "RTXMFG-Universal.status.json", std::ios::binary);
        if (status) {
            string record(131073, '\0');
            status.read(record.data(), record.size());
            record.resize(static_cast<size_t>(status.gcount()));
            xe.parse(record,log.start);
        }
        if (log.paused) {
            line("  游戏最后一条插帧记录为暂停。菜单和读档时可能暂停，请回到实景后再查看。");
        } else if (xe.dlss3) {
            line("  DLSS 3×  ·  已匹配本次启动的帧生成状态");
            if (xe.base>0 && xe.fps>0) {
                char fps[120]{};
                std::snprintf(fps, sizeof fps, "%.1f → %.1f fps",xe.base,xe.fps);
                line("  DLSS 最近一次短采样  " + string(fps));
            }
        } else if (xe.generating) {
            line("  XeMFG 最近一次有效采样  " + xe.factor + "×  ·  来源 DLSS-G");
            if (xe.base>0 && xe.fps>0) {
                char fps[120]{};
                std::snprintf(fps, sizeof fps, "%.1f → %.1f fps",xe.base,xe.fps);
                line("  XeMFG 最后一次短采样  " + string(fps));
            }
        } else if (xe.standalone) {
            line("  XeMFG 状态文件上次更新时未在插帧，约 30 秒刷新一次。");
        }
        if (log.reports) {
            line("  引擎最近一次倍率采样 " + log.latest + "×  ·  前台 " + std::to_string(log.fg)
                + " 次  ·  后台 " + std::to_string(log.bg) + " 次");
            for (size_t factor=1; factor<log.byFactor.size(); ++factor) {
                const auto& c = log.byFactor[factor];
                if (!c.samples) continue;
                line("  " + std::to_string(factor) + "×  成功采样 " + std::to_string(c.samples)
                    + " 次，其中前台 " + std::to_string(c.front)
                    + " 次，前台且开启 HDR10 " + std::to_string(c.frontHdr) + " 次。");
            }
            if (log.bg && !log.fg) line("  请切回游戏并保持 1 至 2 分钟，再检查实际倍率。");
        } else line(log.dlss ? "  已请求插帧，暂无呈现数据。" : "  暂无插帧记录。");
        if (!log.warp && get("frame_warp")=="off") line("  Reflex 2 Frame Warp  已关闭");
        else line(log.warp ? "  Reflex 2 Frame Warp  已工作，最近一次记录累计处理了 " + log.warpCount + " 帧。" :
             "  暂无 Frame Warp 变形记录。请试着转动视角。");
        if (log.splitRequested || log.splitSeen || log.alpha3) {
            line();
            line("HUD 分离与重合成");
            line(log.splitSeen ? "  已收到同一帧的 4K 场景与独立 HUD。" :
                 "  尚未确认独立 HUD。进入有交互提示的实景后再检查。");
            line("  前台 3× 记录中，已提交透明度图 " + std::to_string(log.alpha3) +
                 " 次，重合成选项已获接受 " + std::to_string(log.recompose3) + " 次。");
            if (xe.dlss3 && !log.paused)
                line(xe.composition ? "  插帧工具也记录到场景、UI 透明度与重合成请求。" :
                     xe.alpha ? "  插帧工具记录到 UI 透明度，尚未确认重合成请求。" :
                     "  插帧工具的最近采样未确认 UI 透明度。");
            if (log.uiFallback) line("  本次启动出现过 HUD 回退。请查看 launcher.log 中的 DLSS HUD 记录。");
            line("  这些记录只验证输入和选项。请在转动镜头时观察提示边缘。");
        }
        line();
        line("字幕插件最近记录");
        subtitle(dir, log);
    }
    line();
    line("  检查建议  在实景中转动视角 1 至 2 分钟，正常退出游戏，再运行本工具。");
    line("  工具仅读取当前显示信息与此副本的配置和日志。");
    return 0;
}
