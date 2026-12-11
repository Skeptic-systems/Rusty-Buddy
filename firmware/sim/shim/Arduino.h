// Minimal Arduino stand-in so ui.cpp compiles on a PC for screenshots.
#pragma once
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
using std::max;
using std::min;
uint32_t millis();
inline uint32_t esp_random() { return (uint32_t)rand(); }
