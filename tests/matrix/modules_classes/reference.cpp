// Reference solution: classes across modules (tests/matrix/modules_classes).
// In blocks, `Inventory` is a shared class of the module *inventory*, with
// its members defined out of line in inventory.cpp and declared in
// inventory.hpp; *main* uses its header. Here the program is one file.

#include <iostream>
#include <string>
#include <vector>

// ---- inventory.hpp ----
class Inventory {
public:
    void add(const std::string& item, int count);
    int total() const;
    std::string summary() const;

private:
    std::vector<std::string> names;
    std::vector<int> counts;
};

// ---- inventory.cpp ----
void Inventory::add(const std::string& item, int count) {
    names.push_back(item);
    counts.push_back(count);
}

int Inventory::total() const {
    int sum = 0;
    for (const int count : counts) {
        sum += count;
    }
    return sum;
}

std::string Inventory::summary() const {
    std::string text;
    for (std::size_t i = 0; i < names.size(); ++i) {
        if (i > 0) {
            text += ", ";
        }
        text += names.at(i) + " x" + std::to_string(counts.at(i));
    }
    return text;
}

// ---- main.cpp ----
int main() {
    Inventory shelf;
    shelf.add("apples", 12);
    shelf.add("pears", 5);
    shelf.add("plums", 8);
    std::cout << shelf.summary() << '\n';
    std::cout << "Total: " << shelf.total() << '\n';
    return 0;
}
