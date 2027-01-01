// Reference solution: the operators M3 left to M4 (tests/matrix/pointer_operators).

#include <compare>
#include <iostream>
#include <string>

class Animal {
public:
    virtual ~Animal() = default;
    virtual std::string sound() const = 0;
};

class Dog : public Animal {
public:
    std::string sound() const override {
        return "woof";
    }
    std::string fetch() const {
        return "fetched";
    }
};

class Cat : public Animal {
public:
    std::string sound() const override {
        return "meow";
    }
};

struct Version {
    int major = 0;
    int minor = 0;
    auto operator<=>(const Version&) const = default;
};

// Describes how `a` orders against `b`.
std::string order(const Version& a, const Version& b) {
    const std::strong_ordering result = a <=> b;
    if (result < 0) {
        return "older";
    }
    if (result > 0) {
        return "newer";
    }
    return "the same";
}

int main() {
    int score = 41;
    int* where = &score;
    *where += 1;
    std::cout << "score: " << score << '\n';
    const Dog rex;
    const Cat tom;
    const Animal* pets[2] = {&rex, &tom};
    for (const Animal* pet : pets) {
        std::cout << pet->sound();
        const Dog* dog = dynamic_cast<const Dog*>(pet);
        if (dog != nullptr) {
            std::cout << " and " << dog->fetch();
        }
        std::cout << '\n';
    }
    const Animal* nobody = nullptr;
    std::cout << "nobody is null: " << std::boolalpha << (nobody == nullptr) << '\n';
    const int& view = score;
    int& writable = const_cast<int&>(view);
    writable = 43;
    std::cout << "score now: " << score << '\n';
    std::cout << "2.1 against 2.3: " << order(Version{2, 1}, Version{2, 3}) << '\n';
    std::cout << "3.0 against 2.9: " << order(Version{3, 0}, Version{2, 9}) << '\n';
    return 0;
}
