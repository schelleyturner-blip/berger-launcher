# Berger Probe

A small Fabric mod (about 200 lines) that Berger Launcher's **Frame Cost, measured** feature puts into a throwaway copy of a pack.
It opens one world, fixes time, weather, spawn and render distance, drops the first 200 frames, and records three passes of
20 seconds of frame times (the gap between frames, read from `glfwGetTime`). Berger turns those into `p50_ms`, `p95_ms`,
`p99_ms` and `fps_avg`.

**It refuses to run anywhere else.** It does nothing unless the game folder has `berger-benchmark.json` containing
`"benchmark": true`, and it stops if the world that opened is not the one named in that file. Berger writes that file only
into its own copy, and deletes the copy afterwards.

## Building

Needs JDK 21 and internet access to Fabric's Maven. From this folder:

    gradle build

The jar is `build/libs/berger-probe-fabric-<version>.jar`. Copy it to Berger's data folder as

    <data folder>/probe/berger-probe-fabric.jar

(The Frame Cost panel shows the exact folder.) The GitHub workflow `probe.yml` builds the same jar on demand.

## Status

Written against Minecraft 1.21.1 with Yarn mappings. It has **not** been compiled or run yet. Class and method names
in `BergerProbe.java` come from the 1.21.1 Yarn mappings and may need small changes on the first real build.
Fabric only; NeoForge is next.
