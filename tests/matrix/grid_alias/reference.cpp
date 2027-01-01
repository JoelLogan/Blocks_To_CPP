// Reference solution: type aliases (tests/matrix/grid_alias).
// `std::cin >>` stands for an *ask* block.

#include <iostream>
#include <vector>

using Row = std::vector<int>;
using Grid = std::vector<Row>;

// A size-by-size multiplication table.
Grid table(int size) {
    Grid grid = {};
    for (int i = 1; i <= size; ++i) {
        Row row = {};
        for (int j = 1; j <= size; ++j) {
            row.push_back(i * j);
        }
        grid.push_back(row);
    }
    return grid;
}

int sum(const Grid& grid) {
    int total = 0;
    for (const auto& row : grid) {
        for (const auto& item : row) {
            total += item;
        }
    }
    return total;
}

int main() {
    int size = 0;
    std::cout << "Size: ";
    std::cin >> size;
    const Grid grid = table(size);
    for (const auto& row : grid) {
        for (const auto& item : row) {
            std::cout << item << ' ';
        }
        std::cout << '\n';
    }
    std::cout << "Sum: " << sum(grid) << '\n';
    return 0;
}
