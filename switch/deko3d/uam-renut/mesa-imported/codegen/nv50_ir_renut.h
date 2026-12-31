// SPDX-License-Identifier: MIT
#pragma once

extern "C" unsigned nv50_ir_get_banjo_flags();

// Additional bits of the existing NVSW_UAM_FLAGS cache key.
constexpr unsigned RenutAll = 0x40000000u; // 44, 45 and 46
constexpr unsigned RenutBarriers = 0x20000000u; // 45 alone
