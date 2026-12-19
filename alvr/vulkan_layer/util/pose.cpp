#include "pose.hpp"

#include <cmath>
#include <string.h>

#define UNW_LOCAL_ONLY
#include <libunwind.h>

namespace {

inline HmdMatrix34_t transposeMul33(const HmdMatrix34_t& a) {
  HmdMatrix34_t result;
  for (unsigned i = 0; i < 3; i++) {
    for (unsigned k = 0; k < 3; k++) {
      result.m[i][k] = a.m[k][i];
    }
  }
  result.m[0][3] = a.m[0][3];
  result.m[1][3] = a.m[1][3];
  result.m[2][3] = a.m[2][3];
  return result;
}


inline HmdMatrix34_t matMul33(const HmdMatrix34_t& a, const HmdMatrix34_t& b) {
  HmdMatrix34_t result;
  for (unsigned i = 0; i < 3; i++) {
    for (unsigned j = 0; j < 3; j++) {
      result.m[i][j] = 0.0f;
      for (unsigned k = 0; k < 3; k++) {
        result.m[i][j] += a.m[i][k] * b.m[k][j];
      }
    }
  }
  return result;
}


bool check_pose(const TrackedDevicePose_t & p)
{
  if (p.bPoseIsValid != 1 or p.bDeviceIsConnected != 1)
    return false;

  if (p.eTrackingResult != 200)
    return false;

  auto m = matMul33(p.mDeviceToAbsoluteTracking, transposeMul33(p.mDeviceToAbsoluteTracking));
  for (int i = 0 ; i < 3; ++i )
  {
    for (int j = 0 ; j < 3 ; ++j)
    {
      if (std::abs(m.m[i][j] - (i == j)) > 0.1)
        return false;
    }
  }
  return true;
}

}

// For a smooth experience, the correct pose for a frame must be known.
// Of course this is not part of vulkan parameters, so we must inspect
// the stack.
// The pose is a local variable of CRenderThread::Update or UpdateAsync. vrcompositor
// is stripped since SteamVR 2.16, so these functions can't be found by name. They can
// be recognized by their stack frame, which holds whole arrays of poses and is far
// larger than the frames of the presentation functions between them and this layer.
// In such a frame, look for a TrackedDevicePose_t, with both booleans to true,
// which we compare to 1 to avoid false positives, a tracking result of
// 200, and a rotation matrix (A*transpose(A)) close to identity.
// The HMD is always the first entry of a pose array. The search is repeated for each
// frame because, until the HMD has a valid pose, it can match another tracked device.
// Returns an all zero pose if nothing was found.
TrackedDevicePose_t find_pose_in_call_stack()
{
  constexpr unw_word_t min_frame_size = 0x1000;

  unw_context_t ctx;
  unw_getcontext(&ctx);
  unw_cursor_t cursor;
  unw_init_local(&cursor, &ctx);

  if (unw_step(&cursor) <= 0)
    return {};
  unw_word_t sp;
  unw_get_reg(&cursor, UNW_REG_SP, &sp);
  while (unw_step(&cursor) > 0)
  {
    unw_word_t sp_end;
    unw_get_reg(&cursor, UNW_REG_SP, &sp_end);
    if (sp_end >= sp + min_frame_size)
    {
      for (uintptr_t addr = sp; addr + sizeof(TrackedDevicePose_t) <= sp_end; addr += 4)
      {
        const auto * p = reinterpret_cast<const TrackedDevicePose_t *>(addr);
        if (check_pose(*p))
          return *p;
      }
    }
    sp = sp_end;
  }
  return {};
}
