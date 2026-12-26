package dev.hi.app;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.SharedPreferences;
import android.util.Log;
import android.webkit.JavascriptInterface;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.TimeZone;

/**
 * Hi APP 原生桥（Android 实现，0.1.12 / #16）。
 * 方法名、参数/返回格式与 runtime/app/hi_app_shell.js（桌面参考壳）一致：
 *   app.info / app.platform / app.shell / app.permission / app.log
 *   store.get/set/remove/clear、clipboard.get/set、notify、
 *   fs.read/write/exists/list/remove（files/ 沙箱）
 * 每项能力按 manifest.json 的 permissions 鉴权。
 */
public class NativeBridge {
    private final Context ctx;
    private String appId = "app";
    private String appName = "app";
    private String appVersion = "0.0.0";
    private List<String> permissions = new ArrayList<>();
    private File dataDir;
    private File filesRoot;
    private SharedPreferences store;

    public NativeBridge(Context ctx) {
        this.ctx = ctx;
        loadManifest();
        dataDir = new File(new File(ctx.getFilesDir(), "hi-app-data"), appId);
        filesRoot = new File(dataDir, "files");
        if (!filesRoot.exists()) filesRoot.mkdirs();
        store = ctx.getSharedPreferences("hi_app_store_" + appId, Context.MODE_PRIVATE);
    }

    private void loadManifest() {
        try {
            InputStream in = ctx.getAssets().open("www/manifest.json");
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            byte[] buf = new byte[4096];
            int n;
            while ((n = in.read(buf)) > 0) bos.write(buf, 0, n);
            in.close();
            JSONObject m = new JSONObject(new String(bos.toByteArray(), StandardCharsets.UTF_8));
            if (m.has("id")) appId = m.optString("id", appId);
            if (m.has("name")) appName = m.optString("name", appName);
            if (m.has("version")) appVersion = m.optString("version", appVersion);
            JSONArray ps = m.optJSONArray("permissions");
            if (ps != null) {
                permissions = new ArrayList<>();
                for (int i = 0; i < ps.length(); i++) permissions.add(ps.optString(i, ""));
            } else {
                permissions = Arrays.asList("app", "store", "clipboard", "fs", "notify");
            }
        } catch (Exception e) {
            permissions = Arrays.asList("app", "store", "clipboard", "fs", "notify");
        }
    }

    private boolean hasPerm(String p) {
        return permissions.contains(p);
    }

    private static String ok(String v) {
        try {
            return new JSONObject().put("ok", true).put("value", v == null ? "" : v).toString();
        } catch (Exception e) {
            return "{\"ok\":true,\"value\":\"\"}";
        }
    }

    private static String fail(String msg) {
        try {
            return new JSONObject().put("ok", false).put("error", msg == null ? "" : msg).toString();
        } catch (Exception e) {
            return "{\"ok\":false,\"error\":\"native error\"}";
        }
    }

    @JavascriptInterface
    public String call(String name, String arg) {
        try {
            return dispatch(name == null ? "" : name, arg == null ? "" : arg);
        } catch (Exception e) {
            return fail("原生桥异常: " + e.getMessage());
        }
    }

    private String[] splitFirst(String s) {
        int i = s.indexOf('\n');
        if (i < 0) return new String[]{s, ""};
        return new String[]{s.substring(0, i), s.substring(i + 1)};
    }

    private String dispatch(String name, String arg) throws Exception {
        switch (name) {
            case "app.info":
                return ok("name=" + appName + "\n" +
                        "id=" + appId + "\n" +
                        "version=" + appVersion + "\n" +
                        "platform=android\n" +
                        "shell=android-webview\n" +
                        "permissions=" + joinPerms());
            case "app.platform":
                return ok("android");
            case "app.shell":
                return ok("android-webview");
            case "app.permission":
                return ok(hasPerm(arg) ? "1" : "0");
            case "app.log":
                Log.i("HiApp", arg);
                return ok("1");

            case "store.get": {
                if (!hasPerm("store")) return fail("权限不足: 需要 store 权限");
                String v = store.getString("k:" + arg, null);
                return ok(v == null ? "" : v);
            }
            case "store.set": {
                if (!hasPerm("store")) return fail("权限不足: 需要 store 权限");
                String[] kv = splitFirst(arg);
                if (kv[0].isEmpty()) return fail("store.set: 键不能为空");
                store.edit().putString("k:" + kv[0], kv[1]).commit();
                return ok("1");
            }
            case "store.remove": {
                if (!hasPerm("store")) return fail("权限不足: 需要 store 权限");
                store.edit().remove("k:" + arg).commit();
                return ok("1");
            }
            case "store.clear": {
                if (!hasPerm("store")) return fail("权限不足: 需要 store 权限");
                store.edit().clear().commit();
                return ok("1");
            }

            case "clipboard.get": {
                if (!hasPerm("clipboard")) return fail("权限不足: 需要 clipboard 权限");
                ClipboardManager cm = (ClipboardManager) ctx.getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm == null || !cm.hasPrimaryClip() || cm.getPrimaryClip() == null) return ok("");
                ClipData cd = cm.getPrimaryClip();
                if (cd.getItemCount() == 0) return ok("");
                CharSequence cs = cd.getItemAt(0).coerceToText(ctx);
                return ok(cs == null ? "" : cs.toString());
            }
            case "clipboard.set": {
                if (!hasPerm("clipboard")) return fail("权限不足: 需要 clipboard 权限");
                ClipboardManager cm = (ClipboardManager) ctx.getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm == null) return fail("剪贴板不可用");
                cm.setPrimaryClip(ClipData.newPlainText("hi", arg));
                return ok("1");
            }

            case "notify": {
                if (!hasPerm("notify")) return fail("权限不足: 需要 notify 权限");
                String[] tb = splitFirst(arg);
                String line = isoNow() + "\t" + tb[0] + "\t" + tb[1].replace("\r", " ").replace("\n", " ") + "\n";
                appendText(new File(dataDir, "notifications.log"), line);
                Log.i("HiApp", "[notify] " + tb[0]);
                return ok("1");
            }

            case "fs.read": {
                if (!hasPerm("fs")) return fail("权限不足: 需要 fs 权限");
                File f = sandbox(arg);
                if (f == null) return fail("fs.read: 非法路径（不允许绝对路径或 ..）");
                if (!f.exists() || !f.isFile()) return fail("文件不存在: " + arg);
                return ok(readText(f));
            }
            case "fs.write": {
                if (!hasPerm("fs")) return fail("权限不足: 需要 fs 权限");
                String[] pc = splitFirst(arg);
                File f = sandbox(pc[0]);
                if (f == null) return fail("fs.write: 非法路径（不允许绝对路径或 ..）");
                File parent = f.getParentFile();
                if (parent != null && !parent.exists()) parent.mkdirs();
                writeText(f, pc[1]);
                return ok("1");
            }
            case "fs.exists": {
                if (!hasPerm("fs")) return fail("权限不足: 需要 fs 权限");
                File f = sandbox(arg);
                if (f == null) return fail("fs.exists: 非法路径（不允许绝对路径或 ..）");
                return ok(f.exists() ? "1" : "0");
            }
            case "fs.list": {
                if (!hasPerm("fs")) return fail("权限不足: 需要 fs 权限");
                String rel = (arg.isEmpty() || ".".equals(arg)) ? "." : arg;
                File f = sandbox(rel);
                if (f == null) return fail("fs.list: 非法路径（不允许绝对路径或 ..）");
                if (!f.exists() || !f.isDirectory()) return fail("目录不存在: " + arg);
                File[] kids = f.listFiles();
                List<String> names = new ArrayList<>();
                if (kids != null) {
                    for (File k : kids) names.add(k.isDirectory() ? k.getName() + "/" : k.getName());
                }
                Collections.sort(names);
                StringBuilder sb = new StringBuilder();
                for (int i = 0; i < names.size(); i++) {
                    if (i > 0) sb.append('\n');
                    sb.append(names.get(i));
                }
                return ok(sb.toString());
            }
            case "fs.remove": {
                if (!hasPerm("fs")) return fail("权限不足: 需要 fs 权限");
                File f = sandbox(arg);
                if (f == null || isSame(f, filesRoot)) return fail("fs.remove: 非法路径（不允许绝对路径或 ..）");
                if (!f.exists()) return fail("文件不存在: " + arg);
                deleteRecursive(f);
                return ok("1");
            }
            default:
                return fail("未知原生方法: " + name);
        }
    }

    private String joinPerms() {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < permissions.size(); i++) {
            if (i > 0) sb.append(',');
            sb.append(permissions.get(i));
        }
        return sb.toString();
    }

    private boolean isSame(File a, File b) {
        try {
            return a.getCanonicalPath().equals(b.getCanonicalPath());
        } catch (IOException e) {
            return false;
        }
    }

    /** 相对 filesRoot 的沙箱路径；拒绝空路径、绝对路径、.. 段与越界。 */
    private File sandbox(String rel) {
        if (rel == null || rel.isEmpty()) return null;
        if (rel.indexOf('\0') >= 0) return null;
        if (rel.startsWith("/") || rel.startsWith("\\")) return null;
        if (rel.length() >= 2 && rel.charAt(1) == ':' && Character.isLetter(rel.charAt(0))) return null;
        String[] parts = rel.replace('\\', '/').split("/");
        for (String p : parts) {
            if ("..".equals(p)) return null;
        }
        try {
            File root = filesRoot.getCanonicalFile();
            File f = new File(root, rel).getCanonicalFile();
            String rp = root.getPath();
            String fp = f.getPath();
            if (!fp.equals(rp) && !fp.startsWith(rp + File.separator)) return null;
            return f;
        } catch (IOException e) {
            return null;
        }
    }

    private static void deleteRecursive(File f) {
        if (f.isDirectory()) {
            File[] kids = f.listFiles();
            if (kids != null) {
                for (File k : kids) deleteRecursive(k);
            }
        }
        f.delete();
    }

    private static String readText(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        try {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) bos.write(buf, 0, n);
            return new String(bos.toByteArray(), StandardCharsets.UTF_8);
        } finally {
            in.close();
        }
    }

    private static void writeText(File f, String text) throws IOException {
        FileOutputStream out = new FileOutputStream(f);
        try {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        } finally {
            out.close();
        }
    }

    private static void appendText(File f, String text) throws IOException {
        File parent = f.getParentFile();
        if (parent != null && !parent.exists()) parent.mkdirs();
        FileOutputStream out = new FileOutputStream(f, true);
        try {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        } finally {
            out.close();
        }
    }

    private static String isoNow() {
        SimpleDateFormat df = new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss.SSS'Z'", Locale.US);
        df.setTimeZone(TimeZone.getTimeZone("UTC"));
        return df.format(new Date());
    }
}
