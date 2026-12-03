# Rust calls these over JNI by name; R8 cannot see that and would remove or rename them in release builds.
-keep class {{java_package}}.{{class}} { public static *; }
