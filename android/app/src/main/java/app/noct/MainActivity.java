package app.noct;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.webkit.*;
import android.widget.EditText;

public class MainActivity extends Activity {
    private WebView web;
    private String server = "";

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        web = new WebView(this);
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setDomStorageEnabled(true);
        web.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
                Uri u = r.getUrl();
                if ("https".equals(u.getScheme()) && u.getAuthority().equals(Uri.parse(server).getAuthority())) return false;
                try { startActivity(new Intent(Intent.ACTION_VIEW, u)); } catch (Exception ignored) { }
                return true;
            }
            @Override public void onReceivedError(WebView v, WebResourceRequest r, WebResourceError e) {
                if (r.isForMainFrame()) ask();
            }
        });
        setContentView(web);
        server = getPreferences(MODE_PRIVATE).getString("server", "");
        if (server.isEmpty()) ask(); else web.loadUrl(server);
    }
    private void ask() {
        EditText input = new EditText(this);
        input.setHint("https://имя-пк.сеть.ts.net");
        input.setText(server);
        new AlertDialog.Builder(this).setTitle("Адрес сервера Noct").setView(input).setCancelable(false)
            .setPositiveButton("Подключиться", (d, w) -> {
                server = input.getText().toString().trim();
                if (!server.startsWith("https://")) { ask(); return; }
                getPreferences(MODE_PRIVATE).edit().putString("server", server).apply();
                web.loadUrl(server);
            }).show();
    }
    @Override public void onBackPressed() { if (web.canGoBack()) web.goBack(); else super.onBackPressed(); }
}
