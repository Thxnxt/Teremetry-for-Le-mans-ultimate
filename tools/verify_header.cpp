// Optional ground-truth check against the header YOUR game build ships.
// Untested by the author of this scaffold, who did not have the header.
// Do not copy the official header into this repository.
//
// From a "x64 Native Tools Command Prompt for VS":
//   cl /EHsc /I "<LMU>\Support\SharedMemoryInterface" tools\verify_header.cpp
//   verify_header.exe
// If a type name or include fails, adjust it to match your header.
#include <windows.h>
#include <cstddef>
#include <cstdio>
#include "SharedMemoryInterface.hpp"

#define SIZE(T, expected) \
    std::printf("%-26s %7zu  (layout.rs: %d)%s\n", #T, sizeof(T), expected, sizeof(T) == expected ? "" : "  <-- MISMATCH")

int main() {
    SIZE(TelemWheelV01, 260);
    SIZE(TelemInfoV01, 1888);
    SIZE(VehicleScoringInfoV01, 584);
    SIZE(ScoringInfoV01, 548);
    SIZE(SharedMemoryObjectOut, 324820);
    return 0;
}
