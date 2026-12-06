/* clang-cl 19 lacks the MSVC x64 _udiv128 intrinsic. */
unsigned long long _udiv128(unsigned long long hi, unsigned long long lo,
                            unsigned long long divisor, unsigned long long *remainder)
{
    unsigned long long quotient, rem;
    __asm__("divq %4" : "=a"(quotient), "=d"(rem)
                      : "0"(lo), "1"(hi), "rm"(divisor));
    *remainder = rem;
    return quotient;
}
