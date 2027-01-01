// Reference solution: a bank account class (tests/matrix/bank_account).
// `std::cin >>` and `std::getline(std::cin >> std::ws, ...)` stand for *ask*
// blocks; with one valid answer per line, both print the same.

#include <iostream>
#include <string>

class Account {
public:
    Account(const std::string& name, int opening) : owner(name), balance(opening) {}

    ~Account() {
        std::cout << "Closing the account of " << owner << '\n';
    }

    void deposit(int amount) {
        balance += amount;
    }

    bool withdraw(int amount) {
        if (amount > balance) {
            return false;
        }
        balance -= amount;
        return true;
    }

    std::string owner_name() const {
        return owner;
    }

    int current_balance() const {
        return balance;
    }

private:
    std::string owner;
    int balance;
};

int main() {
    std::string name;
    int opening = 0;
    std::cout << "Owner: ";
    std::getline(std::cin >> std::ws, name);
    std::cout << "Opening balance: ";
    std::cin >> opening;
    Account account(name, opening);
    int count = 0;
    std::cout << "Operations: ";
    std::cin >> count;
    std::cout << '\n';
    for (int i = 0; i < count; ++i) {
        std::string kind;
        int amount = 0;
        std::cout << "d or w: ";
        std::cin >> kind;
        std::cout << "Amount: ";
        std::cin >> amount;
        std::cout << '\n';
        if (kind == "d") {
            account.deposit(amount);
            std::cout << "Deposited " << amount << '\n';
        } else if (account.withdraw(amount)) {
            std::cout << "Withdrew " << amount << '\n';
        } else {
            std::cout << "Refused: " << amount << " is more than the balance" << '\n';
        }
    }
    std::cout << account.owner_name() << " has " << account.current_balance() << '\n';
    return 0;
}
