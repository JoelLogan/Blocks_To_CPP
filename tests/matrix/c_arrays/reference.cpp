// Reference solution: C arrays (tests/matrix/c_arrays).

#include <iostream>

// The largest of `count` numbers in `values`.
int largest(const int values[], int count) {
    int best = values[0];
    for (int i = 1; i < count; ++i) {
        if (values[i] > best) {
            best = values[i];
        }
    }
    return best;
}

int main() {
    int days[7] = {3, 8, 1, 9, 4, 6, 2};
    double grid[2][3] = {{1.5, 2.5, 3.5}, {4.0, 5.0, 6.0}};
    std::cout << "Largest: " << largest(days, 7) << '\n';
    int total = 0;
    for (const int day : days) {
        total += day;
    }
    std::cout << "Total: " << total << '\n';
    days[0] = 10;
    std::cout << "First now: " << days[0] << '\n';
    double grid_sum = 0.0;
    for (const auto& row : grid) {
        for (const double cell : row) {
            grid_sum += cell;
        }
    }
    std::cout << "Grid sum: " << grid_sum << '\n';
    return 0;
}
