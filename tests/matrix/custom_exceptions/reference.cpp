// Reference solution: user exception classes (tests/matrix/custom_exceptions).
// `std::cin >>` stands for an *ask* block.

#include <iostream>
#include <stdexcept>
#include <string>

class InvalidAmount : public std::invalid_argument {
public:
    explicit InvalidAmount(int amount)
        : std::invalid_argument("an amount must be positive, not " + std::to_string(amount)) {}
};

class InsufficientFunds : public std::runtime_error {
public:
    InsufficientFunds(int wanted, int available)
        : std::runtime_error("cannot take " + std::to_string(wanted) + ", only " +
                             std::to_string(available) + " left"),
          missing(wanted - available) {}

    int shortfall() const {
        return missing;
    }

private:
    int missing;
};

// Takes `amount` from `balance`, or throws.
void take(int& balance, int amount) {
    if (amount <= 0) {
        throw InvalidAmount(amount);
    }
    if (amount > balance) {
        throw InsufficientFunds(amount, balance);
    }
    balance -= amount;
}

int main() {
    int balance = 1000;
    int count = 0;
    std::cout << "Withdrawals: ";
    std::cin >> count;
    for (int i = 0; i < count; ++i) {
        int amount = 0;
        std::cout << "Amount: ";
        std::cin >> amount;
        try {
            take(balance, amount);
            std::cout << "Took " << amount << ", " << balance << " left" << '\n';
        } catch (const InsufficientFunds& error) {
            std::cout << "Refused: " << error.what() << " (short by " << error.shortfall() << ")" << '\n';
        } catch (const std::invalid_argument& error) {
            std::cout << "Invalid: " << error.what() << '\n';
        }
    }
    std::cout << "Final balance: " << balance << '\n';
    return 0;
}
