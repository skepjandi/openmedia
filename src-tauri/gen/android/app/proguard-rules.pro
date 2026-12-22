# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# If your project uses WebView with JS, uncomment the following
# and specify the fully qualified class name to the JavaScript interface
# class:
#-keepclassmembers class fqcn.of.javascript.interface.for.webview {
#   public *;
#}

# Uncomment this to preserve the line number information for
# debugging stack traces.
#-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile

# Rust reads the plugin manager through JNI as MainActivity.getPluginManager(). Tauri's generated
# keep rule names TauriActivity, which MainActivity does not extend, so without this R8 removes the
# method and the release app aborts while starting.
-keep class surf.openmedia.MainActivity {
    public app.tauri.plugin.PluginManager getPluginManager();
}
