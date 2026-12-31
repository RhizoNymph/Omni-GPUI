package dev.omni.gallery;

import android.os.Bundle;
import android.view.View;
import android.view.ViewGroup;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityManager;
import dev.gpui.mobile.GpuiInputActivity;

public final class OmniActivity extends GpuiInputActivity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        // AccessKit posts work back to the UI thread. A transient automation
        // client can disconnect between posting an event and forwarding it.
        // Android rejects sends after the last accessibility client leaves.
        AccessibilityManager manager = getSystemService(AccessibilityManager.class);
        View host = gpuiA11yHost();
        if (host != null && host.getParent() instanceof ViewGroup) {
            ViewGroup container = (ViewGroup) host.getParent();
            container.setAccessibilityDelegate(new View.AccessibilityDelegate() {
                @Override public boolean onRequestSendAccessibilityEvent(
                        ViewGroup parent, View child, AccessibilityEvent event) {
                    return manager.isEnabled() &&
                            super.onRequestSendAccessibilityEvent(parent, child, event);
                }
            });
        }
    }
}
