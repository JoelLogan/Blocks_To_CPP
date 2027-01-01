// Reference solution: <filesystem> and reading words (tests/matrix/file_tree).
// The program leaves its folder as it found it: it removes what it creates.
// `std::cin >>` reads one word, as *read word* does.

#include <algorithm>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>

int main() {
    int words = 0;
    std::string word;
    while (std::cin >> word) {
        words += 1;
    }
    std::cout << "Words read: " << words << '\n';
    const std::filesystem::path folder = "scratch";
    std::filesystem::create_directory(folder);
    for (const std::string name : {"b.txt", "a.txt", "c.log"}) {
        std::ofstream file(folder / name);
        file << name << '\n';
    }
    std::vector<std::string> found = {};
    for (const auto& entry : std::filesystem::directory_iterator(folder)) {
        if (entry.path().extension() == ".txt") {
            found.push_back(entry.path().filename().string());
        }
    }
    std::ranges::sort(found);
    for (const auto& name : found) {
        std::cout << "Found " << name << '\n';
    }
    std::filesystem::remove(folder / "c.log");
    std::cout << "c.log is gone: " << std::boolalpha << !std::filesystem::exists(folder / "c.log") << '\n';
    const auto removed = std::filesystem::remove_all(folder);
    std::cout << "Removed " << removed << " more" << '\n';
    return 0;
}
