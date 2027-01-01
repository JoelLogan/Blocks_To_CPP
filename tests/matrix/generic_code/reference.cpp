// Reference solution: templates and constraints (tests/matrix/generic_code).

#include <concepts>
#include <iostream>
#include <string>
#include <vector>

// The largest item of a list that is not empty.
template <typename T>
    requires std::totally_ordered<T>
T largest(const std::vector<T>& items) {
    T best = items.at(0);
    for (const auto& item : items) {
        if (item > best) {
            best = item;
        }
    }
    return best;
}

// Half of a whole number, rounded down.
template <typename T>
    requires std::integral<T>
T half(T value) {
    return value / 2;
}

// A pair of values of the same type.
template <typename T>
class Pair {
public:
    Pair(T a, T b) : first(a), second(b) {}

    T sum() const {
        return first + second;
    }

    void swap() {
        T kept = first;
        first = second;
        second = kept;
    }

    T left() const {
        return first;
    }

private:
    T first;
    T second;
};

int main() {
    std::cout << largest(std::vector<int>{4, 9, 2}) << '\n';
    std::cout << largest(std::vector<std::string>{"pear", "apple", "plum"}) << '\n';
    std::cout << half(7) << ' ' << half(10L) << '\n';
    Pair<int> numbers(3, 4);
    std::cout << numbers.sum() << '\n';
    Pair<std::string> words("tick", "tock");
    words.swap();
    std::cout << words.left() << ' ' << words.sum() << '\n';
    return 0;
}
