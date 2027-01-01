// Reference solution: shapes with inheritance and polymorphism
// (tests/matrix/shape_hierarchy). Its first part is 03 §3.13.3's worked example.

#include <iomanip>
#include <iostream>
#include <memory>
#include <sstream>
#include <string>
#include <vector>

class Shape {
public:
    explicit Shape(const std::string& kind) : name(kind) {}
    virtual ~Shape() = default;

    virtual double area() const = 0;

    std::string describe() const {
        std::ostringstream text;
        text << name << " with area " << std::fixed << std::setprecision(2) << area();
        return text.str();
    }

private:
    std::string name;
};

class Circle : public Shape {
public:
    explicit Circle(double r) : Shape("circle"), radius(r) {}

    double area() const override {
        return 3.14159 * radius * radius;
    }

private:
    double radius;
};

class Rectangle : public Shape {
public:
    Rectangle(const std::string& kind, double w, double h) : Shape(kind), width(w), height(h) {}

    double area() const override {
        return width * height;
    }

private:
    double width;
    double height;
};

class Square final : public Rectangle {
public:
    explicit Square(double side) : Rectangle("square", side, side) {}
};

class Labelled {
public:
    explicit Labelled(const std::string& text) : label(text) {}
    virtual ~Labelled() = default;

    std::string label_text() const {
        return "[" + label + "]";
    }

private:
    std::string label;
};

class Sign final : public Rectangle, public Labelled {
public:
    Sign(double w, double h, const std::string& text) : Rectangle("sign", w, h), Labelled(text) {}
};

int main() {
    std::vector<std::unique_ptr<Shape>> shapes = {};
    shapes.push_back(std::make_unique<Circle>(2.0));
    shapes.push_back(std::make_unique<Rectangle>("rectangle", 3.0, 4.0));
    shapes.push_back(std::make_unique<Square>(2.5));
    double total = 0.0;
    for (const auto& shape : shapes) {
        std::cout << shape->describe() << '\n';
        total += shape->area();
    }
    std::cout << "Total area: " << std::fixed << std::setprecision(2) << total << '\n';
    const Sign sign(1.5, 0.5, "EXIT");
    std::cout << sign.describe() << ' ' << sign.label_text() << '\n';
    return 0;
}
