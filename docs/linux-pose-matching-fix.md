# Linux: fix frames being matched to the wrong head pose on current SteamVR

Applies to the v20 branch (tested on v20.14.1). `master` is not affected: it replaced the
Vulkan layer with SteamVR's direct-mode API in #3398.

## Changelog entry

* Fix image stuck in space and repeated "Desync detected" warnings on Linux with SteamVR 2.16 and later

## Symptoms

* The stream looks like a flat screen fixed in space, or lags behind head movement.
* The dashboard keeps showing "Desync detected. Attempting recovery."

## Cause

The Vulkan layer gets the head pose of each frame from the stack of `vrcompositor`. It located
the right stack frame by the symbol name of `CRenderThread::Update` or `UpdateAsync`. Since
SteamVR 2.16 `vrcompositor` is stripped, so the lookup always fails and the layer sends an
all-zero pose.

Every rotation in the pose history is equally distant from a zero matrix, so
`GetBestPoseMatch()` returned an arbitrary entry. Frames were tagged with an old timestamp and
the headset displayed them at an old head position. The resync only refreshes the tracking
transform, so it could not recover.

## Changes

**Vulkan layer** (`pose.cpp`, `pose.hpp`, `swapchain_base.cpp`)

* Find the render function by the size of its stack frame (at least 4 KiB) instead of by name.
* Search again on every frame instead of caching the first address found. Otherwise, a tracker
  or controller that is valid before the headset could be used for the whole session, as
  reported in #3353.
* Return the pose by value, all zeros if none is found.

**Server driver** (`PoseHistory.cpp`, `PoseHistory.h`, `CEncoder.cpp`)

* Reject matches that are more than about 9 degrees away from the frame's pose.
* When there is no match, use the latest pose, and request a resync at most once per second.
* Log when pose matching is lost or recovered.

The packet format between the layer and the driver is unchanged, and no settings were added.

## Testing

* SteamVR 2.19.7, Quest 2 over USB, Radeon RX 7700 XT, Mesa 26.3.2, CachyOS: the problem was
  present before the change and is gone after it.
* The stack search was checked in a small stripped program with no valid pose, with only a
  tracker, and with a headset and a tracker.
* Not tested: NVIDIA, Wi-Fi streaming, SteamVR versions older than 2.19.7, long sessions.

## Limitations

* The search still depends on the stack layout of `vrcompositor`, so a SteamVR update can break
  it. The stream then falls back to the latest pose, which is slightly less accurate.
* v20.14.1 also needs the layer to implement `vkWaitForPresentKHR`, or `vrcompositor` crashes at
  startup with recent SteamVR and Mesa versions. #3357 fixes this on `master`. Its diff applies to
  v20 together with this fix, and the layer sources compile with Vulkan headers 1.3.204 and
  1.4.370. The tests above used a different local fix for the crash, so the combination with #3357
  has not been tested at runtime.

## Related

* #3326: report of the latency spikes
* #3342 and #3353: earlier fixes for the same problem, closed without being merged
