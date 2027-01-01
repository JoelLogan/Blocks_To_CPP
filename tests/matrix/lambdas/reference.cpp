// Reference solution: lambdas, captures and std::function (tests/matrix/lambdas).
// Its first part is 03 §3.13.2's worked example.

#include <algorithm>
#include <functional>
#include <iostream>
#include <string>
#include <vector>

struct Student {
    std::string name;
    int score = 0;
};

// Applies `step` to every number of `numbers`.
std::vector<int> each(const std::vector<int>& numbers, const std::function<int(int)>& step) {
    std::vector<int> result = {};
    for (const int number : numbers) {
        result.push_back(step(number));
    }
    return result;
}

int main() {
    std::vector<Student> students = {
        Student{.name = "Ada", .score = 93},
        Student{.name = "Grace", .score = 88},
        Student{.name = "Alan", .score = 95},
    };
    std::ranges::sort(students, [](const Student& a, const Student& b) { return a.score > b.score; });
    for (const auto& s : students) {
        std::cout << s.name << ": " << s.score << '\n';
    }
    const int offset = 10;
    const std::vector<int> numbers = {1, 2, 3};
    const std::vector<int> shifted = each(numbers, [offset](int n) { return n + offset; });
    int calls = 0;
    const std::vector<int> squared = each(numbers, [&calls](int n) {
        calls += 1;
        return n * n;
    });
    for (const int n : shifted) {
        std::cout << n << ' ';
    }
    std::cout << '\n';
    for (const int n : squared) {
        std::cout << n << ' ';
    }
    std::cout << '\n';
    std::cout << "calls: " << calls << '\n';
    std::function<std::string(const std::string&)> greet = [](const std::string& name) {
        return "Hello, " + name + "!";
    };
    std::cout << greet("Ada") << '\n';
    return 0;
}
