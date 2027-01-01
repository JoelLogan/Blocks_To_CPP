// Reference solution: threads, a mutex, an atomic, async and a condition
// variable (tests/matrix/worker_threads). The output does not depend on
// how the threads are scheduled: every thread is joined before its result is
// printed, and shared values are locked or atomic.

#include <atomic>
#include <condition_variable>
#include <future>
#include <iostream>
#include <mutex>
#include <queue>
#include <thread>
#include <vector>

// The sum of the numbers from `from` to `to`.
long long sum_range(long long from, long long to) {
    long long total = 0;
    for (long long n = from; n <= to; ++n) {
        total += n;
    }
    return total;
}

int main() {
    std::atomic<int> counted{0};
    long long locked_total = 0;
    std::mutex guard;
    {
        std::vector<std::jthread> workers = {};
        for (int w = 0; w < 4; ++w) {
            workers.emplace_back([w, &counted, &locked_total, &guard] {
                const long long part = sum_range(w * 250LL + 1, (w + 1) * 250LL);
                counted += 250;
                const std::scoped_lock lock(guard);
                locked_total += part;
            });
        }
    }
    std::cout << "Counted: " << counted.load() << '\n';
    std::cout << "Sum 1 to 1000: " << locked_total << '\n';
    std::future<long long> later = std::async(std::launch::async, sum_range, 1LL, 100LL);
    std::cout << "Sum 1 to 100: " << later.get() << '\n';
    std::queue<int> jobs;
    std::mutex jobs_guard;
    std::condition_variable ready;
    bool done = false;
    int handled = 0;
    std::jthread consumer([&] {
        std::unique_lock lock(jobs_guard);
        while (true) {
            ready.wait(lock, [&] { return !jobs.empty() || done; });
            while (!jobs.empty()) {
                handled += jobs.front();
                jobs.pop();
            }
            if (done) {
                return;
            }
        }
    });
    for (int job = 1; job <= 5; ++job) {
        {
            const std::scoped_lock lock(jobs_guard);
            jobs.push(job);
        }
        ready.notify_one();
    }
    {
        const std::scoped_lock lock(jobs_guard);
        done = true;
    }
    ready.notify_one();
    consumer.join();
    std::cout << "Handled: " << handled << '\n';
    return 0;
}
