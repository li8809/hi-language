package dev.hi.app;

import android.app.Activity;
import android.os.Bundle;
import android.net.Uri;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Map;

/**
 * Hi APP Android 宿主（0.1.12 / #16）。
 *
 * 用 https://appassets.androidplatform.net/ 虚拟源托管 assets/www/ 下的
 * 应用包（index.html + app.wasm + hi_runtime.js + hi_app_bridge.js + manifest.json），
 * 由 shouldInterceptRequest 直接从 AssetManager 返回，无需联网、无需额外依赖。
 * 原生能力通过 addJavascriptInterface 注入的 window.hiNative 同步提供。
 */
public class MainActivity extends Activity {
    private WebView webView;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        webView = new WebView(this);
        setContentView(webView);

        WebSettings s = webView.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setMediaPlaybackRequiresUserGesture(false);

        webView.addJavascriptInterface(new NativeBridge(this), "hiNative");
        webView.setWebChromeClient(new WebChromeClient());
        webView.setWebViewClient(new AssetClient());
        webView.loadUrl("https://appassets.androidplatform.net/index.html");
    }

    @Override
    public void onBackPressed() {
        if (webView != null && webView.canGoBack()) {
            webView.goBack();
        } else {
            super.onBackPressed();
        }
    }

    @Override
    protected void onDestroy() {
        if (webView != null) {
            webView.destroy();
            webView = null;
        }
        super.onDestroy();
    }

    /** 把 assets/www/ 映射到 https://appassets.androidplatform.net/。 */
    private class AssetClient extends WebViewClient {
        private final Map<String, String> mime = new HashMap<>();

        AssetClient() {
            mime.put("html", "text/html; charset=utf-8");
            mime.put("js", "application/javascript; charset=utf-8");
            mime.put("wasm", "application/wasm");
            mime.put("json", "application/json; charset=utf-8");
            mime.put("css", "text/css; charset=utf-8");
            mime.put("txt", "text/plain; charset=utf-8");
            mime.put("svg", "image/svg+xml");
            mime.put("png", "image/png");
            mime.put("jpg", "image/jpeg");
            mime.put("jpeg", "image/jpeg");
            mime.put("ico", "image/x-icon");
        }

        private String mimeOf(String path) {
            int dot = path.lastIndexOf('.');
            if (dot < 0 || dot == path.length() - 1) return "application/octet-stream";
            String ext = path.substring(dot + 1).toLowerCase();
            String t = mime.get(ext);
            return t != null ? t : "application/octet-stream";
        }

        @Override
        public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
            Uri uri = request.getUrl();
            if (uri == null || !"appassets.androidplatform.net".equals(uri.getHost())) {
                return null;
            }
            String path = uri.getPath();
            if (path == null || path.isEmpty() || "/".equals(path)) {
                path = "/index.html";
            }
            if (path.contains("..")) {
                return textResponse(403, "forbidden");
            }
            String asset = "www" + path;
            try {
                InputStream in = getAssets().open(asset);
                Map<String, String> headers = new HashMap<>();
                headers.put("Cache-Control", "no-store");
                headers.put("Access-Control-Allow-Origin", "*");
                return new WebResourceResponse(mimeOf(path), "utf-8", 200, "OK", headers, in);
            } catch (IOException e) {
                return textResponse(404, "not found: " + path);
            }
        }

        private WebResourceResponse textResponse(int status, String body) {
            Map<String, String> headers = new HashMap<>();
            headers.put("Cache-Control", "no-store");
            headers.put("Access-Control-Allow-Origin", "*");
            String reason = status == 403 ? "Forbidden" : "Not Found";
            return new WebResourceResponse("text/plain", "utf-8", status, reason, headers,
                    new ByteArrayInputStream(body.getBytes()));
        }
    }
}
