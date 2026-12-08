package dev.berger.probe;

import com.google.gson.Gson;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.rendering.v1.WorldRenderEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.MinecraftClient;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.world.ServerWorld;
import net.minecraft.util.WorldSavePath;
import net.minecraft.util.math.BlockPos;
import org.lwjgl.glfw.GLFW;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Berger Probe. Records real frame times for Berger Launcher, and does nothing else.
 *
 * It only runs in a pack that holds berger-benchmark.json with "benchmark": true. Berger writes that file into a
 * throwaway copy of a pack and nowhere else. Without it this mod logs one line and stays silent. Even with it, the
 * mod stops unless the world that opened is the one named in the file.
 */
public final class BergerProbe implements ClientModInitializer {
    private static final Logger LOG = LoggerFactory.getLogger("berger-probe");
    private static final String FLAG = "berger-benchmark.json";
    private static final String RESULT = "berger-benchmark-result.json";
    private static final int SETTLE_TICKS = 200;

    private enum Phase { WAIT_WORLD, SETTLE, WARMUP, MEASURE, DONE }

    private Path dir;
    private String runId;
    private String world;
    private int renderDistance, warmupFrames, passes, timeOfDay;
    private double passSeconds;

    private Phase phase = Phase.WAIT_WORLD;
    private int settleTicks, warmupSeen;
    private double lastFrame = -1, passStart = -1;
    private List<Double> frames = new ArrayList<>();
    private final List<List<Double>> done = new ArrayList<>();

    @Override
    public void onInitializeClient() {
        dir = FabricLoader.getInstance().getGameDir();
        JsonObject flag;
        try {
            Path file = dir.resolve(FLAG);
            if (!Files.isRegularFile(file)) {
                LOG.info("Not a Berger benchmark copy, so Berger Probe does nothing.");
                return;
            }
            flag = JsonParser.parseString(Files.readString(file, StandardCharsets.UTF_8)).getAsJsonObject();
        } catch (Exception e) {
            LOG.warn("Could not read {}; Berger Probe does nothing.", FLAG);
            return;
        }
        // Only an explicit true counts.
        if (!flag.has("benchmark") || !flag.get("benchmark").isJsonPrimitive() || !flag.get("benchmark").getAsJsonPrimitive().isBoolean() || !flag.get("benchmark").getAsBoolean()) {
            LOG.warn("{} does not say \"benchmark\": true, so Berger Probe refuses to run here.", FLAG);
            return;
        }
        runId = flag.get("run_id").getAsString();
        world = flag.get("world").getAsString();
        renderDistance = flag.get("render_distance").getAsInt();
        warmupFrames = flag.get("warmup_frames").getAsInt();
        passes = flag.get("passes").getAsInt();
        passSeconds = flag.get("pass_seconds").getAsInt();
        timeOfDay = flag.get("time_of_day").getAsInt();
        LOG.info("Benchmark copy found. Measuring {} passes of {} s in world {}.", passes, passSeconds, world);
        ClientTickEvents.END_CLIENT_TICK.register(this::tick);
        WorldRenderEvents.END.register(ctx -> frame());
    }

    // ---- Once per tick: get into the right world, hold it still ----

    private void tick(MinecraftClient mc) {
        try {
            if (phase == Phase.DONE) return;
            MinecraftServer server = mc.getServer();
            if (phase == Phase.WAIT_WORLD) {
                if (mc.world == null || mc.player == null || server == null) return;
                // Refuse to measure anything but the world Berger copied for this.
                Path root = server.getSavePath(WorldSavePath.ROOT).toAbsolutePath().normalize();
                Path folder = root.getFileName() != null && root.getFileName().toString().equals(".") ? root.getParent() : root;
                if (folder == null || folder.getFileName() == null || !folder.getFileName().toString().equals(world)) {
                    fail("The world that opened is not the benchmark world.");
                    return;
                }
                mc.options.getViewDistance().setValue(renderDistance);
                mc.options.getEnableVsync().setValue(false);
                mc.options.getMaxFps().setValue(260);
                mc.getWindow().setVsync(false);
                lock(server);
                phase = Phase.SETTLE;
                return;
            }
            // Keep time and weather where they were put.
            if (mc.world != null && mc.world.getTimeOfDay() != timeOfDay && server != null) lock(server);
            if (phase == Phase.SETTLE && ++settleTicks >= SETTLE_TICKS && mc.worldRenderer.isTerrainRenderComplete()) {
                phase = Phase.WARMUP;
                lastFrame = -1;
            }
        } catch (Throwable t) {
            fail(t.toString());
        }
    }

    /** Fixed noon, clear sky, no cycles, and the player floating at the world spawn. */
    private void lock(MinecraftServer server) {
        server.execute(() -> {
            ServerWorld w = server.getOverworld();
            BlockPos spawn = w.getSpawnPos();
            int y = w.getTopY(net.minecraft.world.Heightmap.Type.MOTION_BLOCKING, spawn.getX(), spawn.getZ()) + 6;
            String[] cmds = {
                "gamerule doDaylightCycle false",
                "gamerule doWeatherCycle false",
                "time set " + timeOfDay,
                "weather clear 1000000",
                "gamemode spectator @a",
                "tp @a " + spawn.getX() + " " + y + " " + spawn.getZ() + " 0 25",
            };
            for (String c : cmds) server.getCommandManager().executeWithPrefix(server.getCommandSource().withSilent(), c);
        });
    }

    // ---- Once per frame: the time since the last frame ----

    private void frame() {
        if (phase != Phase.WARMUP && phase != Phase.MEASURE) return;
        double now = GLFW.glfwGetTime();
        double last = lastFrame;
        lastFrame = now;
        if (last < 0) return;
        if (phase == Phase.WARMUP) {
            // The first frames after the world opens are slow for reasons that have nothing to do with mods.
            if (++warmupSeen >= warmupFrames) {
                phase = Phase.MEASURE;
                passStart = now;
            }
            return;
        }
        frames.add((now - last) * 1000.0);
        if (now - passStart >= passSeconds) {
            done.add(frames);
            frames = new ArrayList<>();
            passStart = now;
            if (done.size() >= passes) finish(null);
        }
    }

    // ---- Writing the answer ----

    private void fail(String why) {
        LOG.error("Berger Probe stopped: {}", why);
        finish(why);
    }

    private void finish(String error) {
        if (phase == Phase.DONE) return;
        phase = Phase.DONE;
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("run_id", runId);
        out.put("complete", error == null && done.size() == passes);
        out.put("error", error);
        List<Map<String, Object>> list = new ArrayList<>();
        for (List<Double> p : done) {
            Map<String, Object> m = new LinkedHashMap<>();
            m.put("frame_ms", p);
            list.add(m);
        }
        out.put("passes", list);
        try {
            Path tmp = dir.resolve(RESULT + ".part");
            Files.writeString(tmp, new Gson().toJson(out), StandardCharsets.UTF_8);
            Files.move(tmp, dir.resolve(RESULT), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
        } catch (IOException e) {
            LOG.error("Could not write the result.", e);
        }
        MinecraftClient.getInstance().scheduleStop();
    }
}
