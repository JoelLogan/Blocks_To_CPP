// Reference solution: a 2D vector with operators (tests/matrix/vector2d).
// `std::cin >>` stands for an *ask* block.

#include <iostream>

class Vector2 {
public:
    Vector2(int px, int py) : x(px), y(py) {
        created += 1;
    }

    Vector2 operator+(const Vector2& other) const {
        return Vector2(x + other.x, y + other.y);
    }

    Vector2 operator*(int factor) const {
        return Vector2(x * factor, y * factor);
    }

    bool operator==(const Vector2& other) const {
        return x == other.x && y == other.y;
    }

    int dot(const Vector2& other) const {
        return x * other.x + y * other.y;
    }

    static int count() {
        return created;
    }

    friend std::ostream& operator<<(std::ostream& out, const Vector2& v) {
        return out << "(" << v.x << ", " << v.y << ")";
    }

private:
    int x;
    int y;
    static inline int created = 0;
};

int main() {
    int ax = 0;
    int ay = 0;
    int bx = 0;
    int by = 0;
    std::cout << "a.x: ";
    std::cin >> ax;
    std::cout << "a.y: ";
    std::cin >> ay;
    std::cout << "b.x: ";
    std::cin >> bx;
    std::cout << "b.y: ";
    std::cin >> by;
    std::cout << '\n';
    const Vector2 a(ax, ay);
    const Vector2 b(bx, by);
    std::cout << "a + b = " << (a + b) << '\n';
    std::cout << "a * 3 = " << (a * 3) << '\n';
    std::cout << "a . b = " << a.dot(b) << '\n';
    std::cout << "a + b == b + a: " << std::boolalpha << ((a + b) == (b + a)) << '\n';
    std::cout << "Vectors made: " << Vector2::count() << '\n';
    return 0;
}
