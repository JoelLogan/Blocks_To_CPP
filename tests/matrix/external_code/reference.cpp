// Reference solution: calling existing code (tests/matrix/external_code).
// In blocks, the two functions and the struct are existing C code, added
// through *C++ declarations* (or a library profile), and *declare external
// function* and *declare external type* make blocks of them.

#include <cstring>
#include <iostream>

// ---- existing code (C++ declarations) ----
extern "C" {
struct LegacyPoint {
    int x;
    int y;
};

int legacy_checksum(const char* text) {
    int sum = 0;
    for (std::size_t i = 0; i < std::strlen(text); ++i) {
        sum = (sum * 31 + static_cast<unsigned char>(text[i])) % 10007;
    }
    return sum;
}

int legacy_distance(LegacyPoint a, LegacyPoint b) {
    const int dx = a.x > b.x ? a.x - b.x : b.x - a.x;
    const int dy = a.y > b.y ? a.y - b.y : b.y - a.y;
    return dx + dy;
}
}

int main() {
    std::cout << "checksum: " << legacy_checksum("Blocks2Cpp") << '\n';
    const LegacyPoint home{1, 2};
    const LegacyPoint shop{4, 6};
    std::cout << "distance: " << legacy_distance(home, shop) << '\n';
    return 0;
}
