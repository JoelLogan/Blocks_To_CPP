// Reference solution: <chrono> and <random> (tests/matrix/stopwatch).
// The elapsed time varies, so the expected output is a pattern
// (stdout.regex); the seeded numbers do not, as std::mt19937's sequence is
// fixed by the standard.

#include <chrono>
#include <iostream>
#include <random>
#include <thread>

int main() {
    std::mt19937 engine(2027);
    std::cout << "Seeded:";
    for (int i = 0; i < 3; ++i) {
        std::cout << ' ' << engine() % 100;
    }
    std::cout << '\n';
    const auto start = std::chrono::steady_clock::now();
    std::this_thread::sleep_for(std::chrono::milliseconds(20));
    const auto elapsed = std::chrono::duration_cast<std::chrono::milliseconds>(
        std::chrono::steady_clock::now() - start);
    std::cout << "At least 20 ms: " << std::boolalpha << (elapsed.count() >= 20) << '\n';
    std::cout << "Elapsed: " << elapsed.count() << " ms" << '\n';
    const auto today = std::chrono::system_clock::now();
    std::cout << "After 2026: " << (today > std::chrono::sys_days{std::chrono::year{2026} / 1 / 1}) << '\n';
    return 0;
}
