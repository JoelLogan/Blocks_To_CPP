// Reference solution: the fundamental types (tests/matrix/number_types).
// `std::cin >>` stands for an *ask* block.

#include <cstddef>
#include <iomanip>
#include <iostream>
#include <vector>

int main() {
    unsigned long long big = 0;
    float price = 0.0f;
    std::cout << "A large count: ";
    std::cin >> big;
    std::cout << "A price: ";
    std::cin >> price;
    std::cout << '\n';
    const unsigned int small = 7u;
    const long distance = 10L;
    const long long doubled = static_cast<long long>(big) * 2LL;
    const std::size_t items = static_cast<std::size_t>(3);
    const auto sum = small + 1u;
    std::cout << "unsigned: " << small << " + 1 = " << sum << '\n';
    std::cout << "unsigned wraps: " << (small - 8u) << '\n';
    std::cout << "long: " << distance * 3L << '\n';
    std::cout << "long long: " << doubled << '\n';
    std::vector<int> list = {4, 5, 6};
    std::cout << "size_t: " << list.size() * items << '\n';
    const float total = price * 2.0f;
    std::cout << "float: " << std::fixed << std::setprecision(2) << total << '\n';
    const double ratio = static_cast<double>(price) / 3.0;
    std::cout << "double from float: " << std::setprecision(4) << ratio << '\n';
    return 0;
}
