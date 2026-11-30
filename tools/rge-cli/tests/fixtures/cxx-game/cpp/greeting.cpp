// Uses std::string, so the library needs the C++ runtime at load time.
#include <string>

extern "C" unsigned long greeting_length() {
    std::string greeting = "hello from C++";
    return greeting.size();
}
