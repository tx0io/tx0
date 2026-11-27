int control(int n, int *a)
{
	int sum = 0;
	if (n < 0)
		return -1;
	else if (n == 0)
		return 0;
	else {
		sum = 1;
	}
	while (n--)
		sum += a[n];
	do {
		sum--;
	} while (sum > 100);
	for (int i = 0, j = n; i < j; i++, j--)
		continue;
	for (;;)
		break;
	for (sum = 0; sum < 3; )
		sum++;
	switch (n) {
	case 1:
	case 2:
		sum = 2;
		break;
	default:
		;
	}
	goto out;
out:
	return sum;
}

void labels(void)
{
	{ first: }
	second: int after_label = 1;
}
