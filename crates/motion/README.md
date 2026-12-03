# parallax-motion

Motion for [GPUI](https://www.gpui.rs) apps, part of [Parallax](https://github.com/xuckless/parallax): animated values
that retarget mid-flight and keep their velocity, every Flutter curve, springs and decay, chains of effects, implicit,
layout and shared-element transitions, and a small page stack with each platform's page transition. Built on GPUI's own
animation element; schedules no frames while nothing moves; obeys the OS reduce-motion setting.

Apps depend on the `parallax` facade, which re-exports this crate as `parallax::motion`; see
[docs/motion.md](https://github.com/xuckless/parallax/blob/main/docs/motion.md).

Ports code from Flutter and flutter_animate (BSD-3-Clause) and React Native Reanimated (MIT). See `NOTICE`.
