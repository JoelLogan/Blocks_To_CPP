// Reference solution: pointers, references, smart pointers and move semantics
// (tests/matrix/linked_list). `std::cin >>` stands for an *ask* block.

#include <iostream>
#include <memory>
#include <string>
#include <utility>
#include <vector>

struct Node {
    int value = 0;
    std::unique_ptr<Node> next = nullptr;
};

// Puts `value` in front of the list that `head` owns.
void push_front(std::unique_ptr<Node>& head, int value) {
    auto node = std::make_unique<Node>();
    node->value = value;
    node->next = std::move(head);
    head = std::move(node);
}

int sum(const Node* node) {
    int total = 0;
    while (node != nullptr) {
        total += node->value;
        node = node->next.get();
    }
    return total;
}

// Doubles the number `target` refers to, through its address.
void double_it(int* target) {
    *target = *target * 2;
}

// Takes the words it is given, without copying them.
std::size_t keep(std::vector<std::string>&& words) {
    const std::vector<std::string> kept = std::move(words);
    return kept.size();
}

int main() {
    int count = 0;
    std::cout << "How many numbers? ";
    std::cin >> count;
    std::unique_ptr<Node> head = nullptr;
    for (int i = 0; i < count; ++i) {
        int value = 0;
        std::cout << "Number: ";
        std::cin >> value;
        push_front(head, value);
    }
    std::cout << '\n';
    std::cout << "First: " << head->value << '\n';
    std::cout << "Sum: " << sum(head.get()) << '\n';
    int first = head->value;
    int& alias = first;
    double_it(&alias);
    std::cout << "Doubled: " << first << '\n';
    const std::shared_ptr<int> shared = std::make_shared<int>(5);
    const std::shared_ptr<int> other = shared;
    std::cout << "Owners: " << shared.use_count() << '\n';
    std::vector<std::string> words = {"one", "two", "three"};
    std::cout << "Kept: " << keep(std::move(words)) << '\n';
    return 0;
}
