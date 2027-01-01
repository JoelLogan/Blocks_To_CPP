// Reference solution: raw new and delete, behind *manual memory*
// (tests/matrix/manual_memory). `std::cin >>` stands for an *ask* block.

#include <iostream>

struct Counter {
    int hits = 0;
};

int main() {
    int size = 0;
    std::cout << "Size: ";
    std::cin >> size;
    int* squares = new int[size];
    for (int i = 0; i < size; ++i) {
        squares[i] = (i + 1) * (i + 1);
    }
    int total = 0;
    for (int i = 0; i < size; ++i) {
        total += squares[i];
    }
    delete[] squares;
    Counter* counter = new Counter();
    counter->hits += total;
    std::cout << "Sum of squares: " << counter->hits << '\n';
    delete counter;
    return 0;
}
