// Reference solution: pair, tuple, optional, variant and the structured
// binding (tests/matrix/optional_results). `std::cin >>` stands for an *ask* block.

#include <iostream>
#include <map>
#include <optional>
#include <string>
#include <tuple>
#include <utility>
#include <variant>
#include <vector>

// The position of `wanted` in `items`, if it is there.
std::optional<int> find(const std::vector<std::string>& items, const std::string& wanted) {
    for (int i = 0; i < static_cast<int>(items.size()); ++i) {
        if (items.at(static_cast<std::size_t>(i)) == wanted) {
            return i;
        }
    }
    return std::nullopt;
}

// The smallest and largest of the numbers, and how many there are.
std::tuple<int, int, int> stats(const std::vector<int>& numbers) {
    int low = numbers.at(0);
    int high = numbers.at(0);
    for (const int n : numbers) {
        if (n < low) {
            low = n;
        }
        if (n > high) {
            high = n;
        }
    }
    return {low, high, static_cast<int>(numbers.size())};
}

// A reading is either a number or an error message.
std::variant<int, std::string> reading(int index) {
    if (index < 0) {
        return std::string("no reading");
    }
    return index * 100;
}

int main() {
    const std::vector<std::string> fruit = {"apple", "pear", "plum"};
    const std::optional<int> at = find(fruit, "pear");
    std::cout << "pear at " << at.value_or(-1) << '\n';
    std::cout << "kiwi found: " << std::boolalpha << find(fruit, "kiwi").has_value() << '\n';
    const auto [low, high, count] = stats({7, 2, 9, 4});
    std::cout << low << " to " << high << " in " << count << '\n';
    const std::pair<std::string, int> best = {"Ada", 93};
    std::cout << best.first << " has " << best.second << '\n';
    std::map<std::string, int> ages = {{"Ada", 36}, {"Alan", 41}};
    for (const auto& [name, age] : ages) {
        std::cout << name << " is " << age << '\n';
    }
    int index = 0;
    std::cout << "Index: ";
    std::cin >> index;
    for (const int i : {index, -1}) {
        const std::variant<int, std::string> value = reading(i);
        if (std::holds_alternative<int>(value)) {
            std::cout << "reading " << std::get<int>(value) << '\n';
        } else {
            std::cout << std::get<std::string>(value) << '\n';
        }
    }
    return 0;
}
