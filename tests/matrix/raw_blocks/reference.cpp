// Reference solution: the rows that are Raw C++ blocks (tests/matrix/raw_blocks).
// In blocks, each marked part is a *C++ declarations* or *C++ statements*
// block; the rest are ordinary blocks.

#include <cstdint>
#include <iostream>

// ---- C++ declarations: a macro, a union, bit-fields, a variadic template ----
#define SQUARE(x) ((x) * (x))

union Number {
    std::int32_t whole;
    float decimal;
};

struct Flags {
    unsigned ready : 1;
    unsigned level : 3;
};

template <typename... Args>
int count_args(Args... /*args*/) {
    return static_cast<int>(sizeof...(Args));
}

template <typename T>
const char* kind(T) {
    return "other";
}

template <>
const char* kind<int>(int) {
    return "int";
}

int main() {
    std::cout << "SQUARE(7): " << SQUARE(7) << '\n';
    Number number{};
    number.whole = 65;
    std::cout << "union whole: " << number.whole << '\n';
    Flags flags{1, 5};
    std::cout << "flags: " << flags.ready << ' ' << flags.level << '\n';
    std::cout << "arguments: " << count_args(1, 'a', 2.5) << '\n';
    std::cout << "kind: " << kind(3) << ' ' << kind(3.0) << '\n';
    // ---- C++ statements: a goto ----
    int tries = 0;
again:
    tries += 1;
    if (tries < 3) {
        goto again;
    }
    std::cout << "tries: " << tries << '\n';
    return 0;
}
