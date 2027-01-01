// Reference solution: <algorithm>, <numeric> and ranges (tests/matrix/algorithms).

#include <algorithm>
#include <iostream>
#include <numeric>
#include <ranges>
#include <vector>

int main() {
    std::vector<int> numbers(10);
    std::iota(numbers.begin(), numbers.end(), 1);
    std::cout << "Sum: " << std::accumulate(numbers.begin(), numbers.end(), 0) << '\n';
    const auto even = std::ranges::count_if(numbers, [](int n) { return n % 2 == 0; });
    std::cout << "Even: " << even << '\n';
    std::vector<int> squares(numbers.size());
    std::ranges::transform(numbers, squares.begin(), [](int n) { return n * n; });
    std::cout << "Largest square: " << *std::ranges::max_element(squares) << '\n';
    std::ranges::reverse(numbers);
    std::cout << "First after reversing: " << numbers.front() << '\n';
    std::cout << "Odd, tripled:";
    for (const int n : numbers | std::views::filter([](int n) { return n % 2 == 1; }) |
                           std::views::transform([](int n) { return n * 3; })) {
        std::cout << ' ' << n;
    }
    std::cout << '\n';
    std::vector<int> unsorted = {5, 3, 8, 1};
    std::ranges::sort(unsorted);
    std::cout << "Has 8: " << std::boolalpha << std::ranges::binary_search(unsorted, 8) << '\n';
    return 0;
}
