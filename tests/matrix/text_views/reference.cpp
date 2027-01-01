// Reference solution: string_view and <iomanip> (tests/matrix/text_views).
// `std::getline(std::cin >> std::ws, ...)` stands for an *ask* block.

#include <iomanip>
#include <iostream>
#include <string>
#include <string_view>

// The first word of `text`, without copying it.
std::string_view first_word(std::string_view text) {
    const std::size_t space = text.find(' ');
    return space == std::string_view::npos ? text : text.substr(0, space);
}

int main() {
    std::string name;
    std::cout << "Full name: ";
    std::getline(std::cin >> std::ws, name);
    const std::string_view view = name;
    std::cout << "First word: " << first_word(view) << '\n';
    std::cout << "Starts with Ada: " << std::boolalpha << view.starts_with("Ada") << '\n';
    std::cout << "Length: " << view.size() << '\n';
    std::cout << '[' << std::setw(8) << std::left << "left" << ']' << '\n';
    std::cout << '[' << std::setw(8) << std::right << "right" << ']' << '\n';
    std::cout << '[' << std::setw(6) << std::setfill('0') << 42 << ']' << std::setfill(' ') << '\n';
    std::cout << std::fixed << std::setprecision(3) << 3.14159 << '\n';
    std::cout << std::hex << 255 << std::dec << ' ' << 255 << '\n';
    return 0;
}
